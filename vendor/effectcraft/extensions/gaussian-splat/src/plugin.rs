//! The EffectCraft effect: `org.effectcraft.gaussian-splat`.
//!
//! Applying it to a layer renders a capture into that layer, so the result composites like any
//! other footage: masks, blend modes, track mattes, colour management and the layer's own
//! transform all apply on top. The camera is the effect's own (an orbit rig, not the comp's 3D
//! camera) because a splat capture brings its own world space — a comp camera's position is in
//! comp pixels, and mixing the two invites a scene that is invisible or a hundred units wide.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use effectcraft_effects::plugin::{EffectPlugin, PluginFrame, PluginManifest, PluginParam, PluginParamKind, PluginParams, register_plugin};

use crate::camera::{Camera, Up};
use crate::loader::{Gaussians, load};
use crate::predict;
use crate::render::{Blend, Frame, Options, render_over};

const ID: &str = "org.effectcraft.gaussian-splat";
/// How many captures stay in memory (each is ~56 bytes a splat).
const CACHE_SLOTS: usize = 3;

fn p(id: &str, name: &str, kind: PluginParamKind) -> PluginParam {
    PluginParam { id: id.to_string(), name: name.to_string(), kind }
}

fn manifest() -> PluginManifest {
    PluginManifest {
        api: 1,
        id: ID.to_string(),
        name: "Gaussian Splat".to_string(),
        category: "3D Channel".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        author: "EffectCraft contributors".to_string(),
        description: "Renders a 3D Gaussian splatting capture (.ply or .splat) into the layer: \
                      EWA projection, Mip anti-aliasing, depth-sorted alpha compositing."
            .to_string(),
        params: vec![
            p("file", "Capture", PluginParamKind::File { filters: vec!["ply".into(), "splat".into(), "png".into(), "jpg".into(), "jpeg".into(), "webp".into()] }),
            p("turn3d", "Turn to 3D", PluginParamKind::Checkbox { default: false }),
            p("export_ply", "Export .ply next to image", PluginParamKind::Checkbox { default: false }),
            p(
                "fov",
                "Field of View",
                PluginParamKind::Slider { default: 45.0, min: 5.0, max: 150.0, slider_min: Some(10.0), slider_max: Some(90.0), decimals: 1 },
            ),
            p("yaw", "Orbit Y", PluginParamKind::Angle { default: 0.0 }),
            p("pitch", "Orbit X", PluginParamKind::Angle { default: 0.0 }),
            p("roll", "Roll", PluginParamKind::Angle { default: 0.0 }),
            p(
                "distance",
                "Distance",
                PluginParamKind::Slider { default: 0.0, min: 0.0, max: 1.0e6, slider_min: Some(0.0), slider_max: Some(100.0), decimals: 3 },
            ),
            p(
                "pan_x",
                "Pan X",
                PluginParamKind::Slider { default: 0.0, min: -1.0e6, max: 1.0e6, slider_min: Some(-10.0), slider_max: Some(10.0), decimals: 3 },
            ),
            p(
                "pan_y",
                "Pan Y",
                PluginParamKind::Slider { default: 0.0, min: -1.0e6, max: 1.0e6, slider_min: Some(-10.0), slider_max: Some(10.0), decimals: 3 },
            ),
            p("up", "World Up", PluginParamKind::Popup { options: vec!["Y down (COLMAP / 3DGS)".into(), "Y up".into(), "Z up".into()], default: 0 }),
            p("exposure", "Exposure", PluginParamKind::Slider { default: 1.0, min: 0.0, max: 16.0, slider_min: Some(0.0), slider_max: Some(4.0), decimals: 2 }),
            p(
                "opacity",
                "Opacity",
                PluginParamKind::Slider { default: 100.0, min: 0.0, max: 200.0, slider_min: Some(0.0), slider_max: Some(100.0), decimals: 0 },
            ),
            p(
                "size",
                "Splat Size",
                PluginParamKind::Slider { default: 100.0, min: 10.0, max: 400.0, slider_min: Some(25.0), slider_max: Some(200.0), decimals: 0 },
            ),
            p("mip", "Anti-alias (Mip filter)", PluginParamKind::Checkbox { default: true }),
            p(
                "mip_px",
                "Anti-alias Width",
                PluginParamKind::Slider { default: 1.0, min: 0.2, max: 4.0, slider_min: Some(0.5), slider_max: Some(2.5), decimals: 2 },
            ),
            p(
                "blur",
                "3D Smoothing",
                PluginParamKind::Slider { default: 0.0, min: 0.0, max: 1000.0, slider_min: Some(0.0), slider_max: Some(100.0), decimals: 2 },
            ),
            p(
                "budget",
                "Splat Budget",
                PluginParamKind::Slider {
                    default: 400_000.0,
                    min: 1_000.0,
                    max: 12_000_000.0,
                    slider_min: Some(50_000.0),
                    slider_max: Some(4_000_000.0),
                    decimals: 0,
                },
            ),
            p(
                "blend",
                "Blend With Layer",
                PluginParamKind::Popup { options: vec!["Over".into(), "Behind".into(), "Add".into(), "Replace".into()], default: 0 },
            ),
        ],
    }
}

/// One cached capture, keyed by path and invalidated by modified time and size.
struct Entry {
    mtime: Option<std::time::SystemTime>,
    len: u64,
    splats: Arc<Gaussians>,
    /// Set once the reconstructed ply has been written for this version of the source.
    exported: bool,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Entry>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, Entry>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A capture from the cache, parsed on first use and again when the file changes.
///
/// Parsing a million-splat capture takes a moment, and an effect renders every frame, so the
/// arrays outlive the frame. A 1M-splat capture is ~56 MB; only [`CACHE_SLOTS`] are kept.
fn capture(path: &Path) -> Result<Arc<Gaussians>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mtime = meta.modified().ok();
    let len = meta.len();
    let mut guard = cache().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(e) = guard.get(path)
        && e.len == len
        && e.mtime == mtime
    {
        return Ok(Arc::clone(&e.splats));
    }
    let splats = Arc::new(load(path)?);
    if guard.len() >= CACHE_SLOTS
        && let Some(k) = guard.keys().next().cloned()
    {
        guard.remove(&k);
    }
    guard.insert(path.to_path_buf(), Entry { mtime, len, splats: Arc::clone(&splats), exported: false });
    Ok(splats)
}

/// The capture reconstructed from an image, and the export toggle's effect on it.
///
/// Reconstruction runs on the first draw after the image is picked (seconds: one forward pass
/// of the U-Net on the CPU) and is cached by path, mtime and size, so keyframing afterwards is
/// free. Ticking "Export .ply next to image" writes the raw-activation ply once per version of
/// the source image, next to it.
fn capture_image(path: &Path, export: bool) -> Result<Arc<Gaussians>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mtime = meta.modified().ok();
    let len = meta.len();
    let mut guard = cache().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(e) = guard.get(path)
        && e.len == len
        && e.mtime == mtime
    {
        let needs_export = export && !e.exported;
        let splats = Arc::clone(&e.splats);
        if needs_export {
            write_export(path)?;
            if let Some(e) = guard.get_mut(path) {
                e.exported = true;
            }
        }
        return Ok(splats);
    }
    let rec = predict::reconstruct(path)?;
    log::info!(
        "gaussian splat: image reconstructed, {}/{} splats kept",
        rec.kept,
        predict::MODEL_SPLATS
    );
    let splats = Arc::new(rec.splats);
    if guard.len() >= CACHE_SLOTS
        && let Some(k) = guard.keys().next().cloned()
    {
        guard.remove(&k);
    }
    let exported = if export {
        write_export(path)?;
        true
    } else {
        false
    };
    guard.insert(path.to_path_buf(), Entry { mtime, len, splats: Arc::clone(&splats), exported });
    Ok(splats)
}

/// Write the reconstructed ply next to its source image; the export re-runs the predictor for
/// its raw activations (a cache of raw arrays would double the memory of every capture).
fn write_export(source: &Path) -> Result<(), String> {
    let rec = predict::reconstruct(source)?;
    let out = predict::export_path(source);
    predict::write_ply(&rec.raw, &out)?;
    log::info!("gaussian splat: exported {}", out.display());
    Ok(())
}

fn camera_from(params: &PluginParams, g: &Gaussians) -> Camera {
    let up = match params.f("up") as u32 {
        1 => Up::YUp,
        2 => Up::ZUp,
        _ => Up::YDown,
    };
    let cam = Camera {
        target: g.centre(),
        yaw: params.f("yaw") as f32,
        pitch: params.f("pitch") as f32,
        roll: params.f("roll") as f32,
        distance: params.f("distance").max(0.0) as f32,
        fov_y: params.f("fov") as f32,
        pan: [params.f("pan_x") as f32, params.f("pan_y") as f32],
        up,
    };
    if cam.distance > 0.0 {
        cam
    } else {
        // distance 0 = auto-frame the capture
        Camera { pan: cam.pan, ..cam.framed(g.centre(), g.extent()) }
    }
}

fn frame_of(f: &PluginFrame, fov_y: f32) -> Frame {
    let (w, h) = (f.width as usize, f.height as usize);
    // Framing follows the layer, so a capture keeps its composition when the comp is rendered at
    // preview resolution or as a region of interest; without a layer size, the buffer is the frame.
    let layer = if f.layer_size[0] > 0.0 && f.layer_size[1] > 0.0 { f.layer_size } else { [w as f64, h as f64] };
    let half = (fov_y.clamp(1.0, 179.0) as f64 * 0.5).to_radians().tan();
    let focal = (layer[1].max(1.0) * f.scale * 0.5) / half;
    let c = f.to_buffer_px([layer[0] * 0.5, layer[1] * 0.5]);
    Frame { width: w, height: h, cx: c[0] as f32, cy: c[1] as f32, focal: focal as f32 }
}

struct Splat;

impl EffectPlugin for Splat {
    fn manifest(&self) -> &PluginManifest {
        static M: OnceLock<PluginManifest> = OnceLock::new();
        M.get_or_init(manifest)
    }

    fn render(&self, frame: &mut PluginFrame, params: &PluginParams, _time: f64) -> Result<(), String> {
        let path = params.file("file")?;
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_image = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp");
        let g = if is_image {
            if !params.b("turn3d") {
                return Err("an image is selected: tick Turn to 3D to reconstruct it, or choose a .ply / .splat capture".to_string());
            }
            capture_image(Path::new(path), params.b("export_ply"))?
        } else {
            capture(Path::new(path))?
        };
        let cam = camera_from(params, &g);
        let extent = g.extent().max(1e-6);
        let opts = Options {
            budget: params.f("budget").clamp(1.0, 12_000_000.0) as usize,
            size: (params.f("size") / 100.0) as f32,
            opacity: (params.f("opacity") / 100.0) as f32,
            exposure: params.f("exposure") as f32,
            mip: params.b("mip"),
            mip_px: params.f("mip_px").max(0.05) as f32,
            // "3D smoothing" is a percentage of the capture's size, so it means the same thing
            // in a capture measured in metres and one measured in arbitrary units.
            blur: (params.f("blur") / 100.0) as f32 * extent,
            near: extent * 1e-5,
            blend: Blend::from_index(params.f("blend") as u32),
            ..Options::default()
        };
        let f = frame_of(frame, params.f("fov") as f32);
        let stats = render_over(&g, &cam, &f, &opts, frame.pixels)?;
        if stats.budget_hit {
            log::debug!("gaussian splat: {} of {} splats drawn (budget)", stats.drawn, stats.projected);
        }
        Ok(())
    }

    fn source(&self) -> String {
        "effectcraft-gaussian-splat (bundled extension)".to_string()
    }
}

/// Register the effect once; a second call returns the first result.
pub fn register() -> Result<(), String> {
    static ONCE: OnceLock<Result<(), String>> = OnceLock::new();
    ONCE.get_or_init(|| register_plugin(Arc::new(Splat)).map(|_| ())).clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use effectcraft_effects::plugin::PluginParamKind;

    #[test]
    fn the_manifest_is_valid_and_offers_a_capture_file() {
        let m = manifest();
        assert!(m.validate().is_ok());
        assert_eq!(m.id, ID);
        assert!(m.has_file_params(), "the capture is a file parameter");
        // and it is refused for sandboxed WebAssembly plug-ins
        assert!(m.validate_wasm().is_err());
        // every parameter id is unique and every slider range is sane
        let mut ids: Vec<&str> = m.params.iter().map(|p| p.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), m.params.len());
        for p in &m.params {
            if let PluginParamKind::Slider { default, min, max, .. } = &p.kind {
                assert!(min <= default && default <= max, "{}", p.id);
            }
        }
        // the file parameter takes no slot in the flattened values
        assert_eq!(m.flat_len(), m.params.len() - 1);
    }

    #[test]
    fn registering_twice_is_fine() {
        assert_eq!(register(), Ok(()));
        assert_eq!(register(), Ok(()));
        assert!(register_plugin(Arc::new(Splat)).is_err(), "the id is taken");
    }

    #[test]
    fn framing_follows_the_layer_not_the_buffer() {
        // A half-resolution preview of a 1920×1080 layer: the focal length halves with the buffer,
        // and the principal point stays in the middle of the frame.
        let px = vec![[0.0f32; 4]; 960 * 540];
        let mut w = px;
        let mut frame = PluginFrame { width: 960, height: 540, pixels: &mut w, scale: 0.5, layer_size: [1920.0, 1080.0], offset: [0.0, 0.0] };
        let f = frame_of(&frame, 45.0);
        assert_eq!((f.width, f.height), (960, 540));
        assert!((f.cx - 480.0).abs() < 1e-3 && (f.cy - 270.0).abs() < 1e-3, "{f:?}");
        assert!((f.focal - 270.0 / (22.5f32).to_radians().tan()).abs() < 0.01, "{f:?}");
        // a region of interest moves the principal point with it: the frame centre is still the
        // layer's centre, now 100 px right and 50 px down inside the buffer
        frame.offset = [100.0, 50.0];
        let f2 = frame_of(&frame, 45.0);
        assert!((f2.cx - 580.0).abs() < 1e-3 && (f2.cy - 320.0).abs() < 1e-3, "{f2:?}");
    }
}
