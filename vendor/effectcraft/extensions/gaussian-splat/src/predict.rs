//! Single-view reconstruction: an image in, a Gaussian-splat capture out.
//!
//! The model is the Splatter Image predictor (Szymanowicz et al., CVPR 2024, arXiv:2312.13134):
//! reconstruction as image-to-image translation — one U-Net whose output image has one Gaussian
//! per pixel. Weights are the authors' Objaverse-LVIS checkpoint, exported once to ONNX
//! (`image2splat/export_onnx.py`): the trace includes the network, the depth unprojection and
//! the camera transform, so this side does no 3D math — it feeds a 128×128 image and reads six
//! raw-activation arrays back.
//!
//! The ONNX file is looked up in `<data>/effectcraft/models/splatter_image_lvis.onnx`
//! (`$XDG_DATA_HOME` or `~/.local/share`). It is not bundled: 226 MB of weights do not belong
//! in a source tree, and the reader gets an error naming the expected path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use tract_onnx::prelude::*;

use crate::loader::{Gaussians, SH_C0};

/// The model file name, and the default directory relative to the XDG data home.
pub const MODEL_FILE: &str = "splatter_image_lvis.onnx";
/// The model resolution: the U-Net sees exactly this.
pub const MODEL_RES: usize = 128;
/// The largest image decoded for reconstruction.
pub const MAX_IMAGE_BYTES: usize = 64 << 20;
/// Splats per capture: one per output-image pixel, before the opacity cut.
pub const MODEL_SPLATS: usize = 16_384;
/// The model was trained on images whose foreground fills this fraction of the frame
/// (the authors' demo default).
const FOREGROUND_RATIO: f32 = 0.65;
/// Distance (0–255 RGB Euclidean) at which a pixel counts as one of the border's background
/// colours.
const BACKGROUND_TOLERANCE: f32 = 32.0;
/// Splats below this opacity (raw logit) are dropped, as in the authors' demo.
const OPACITY_KEEP: f32 = -2.5;

/// The rotation from the model's world (front camera on +X, +Z up) into the renderer's
/// canonical orbit world, so a reconstructed capture fronts correctly at the effect's defaults
/// (eye on -Z looking at the origin, +Y down). Columns are the images of the model-world basis
/// vectors (1,0,0), (0,1,0), (0,0,1).
const RECON_TO_RENDER: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0]];
/// The quaternion of [`RECON_TO_RENDER`], `(w, x, y, z)`.
const RECON_TO_RENDER_Q: [f32; 4] = [0.5, 0.5, 0.5, -0.5];

/// Where the model file is expected: `<data>/effectcraft/models/<MODEL_FILE>`.
pub fn model_path() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME").unwrap_or_default();
            PathBuf::from(home).join(".local/share")
        });
    data.join("effectcraft/models").join(MODEL_FILE)
}

/// One session per process, behind a mutex: the 226 MB model loads once and stays planned.
struct Session {
    key: (u64, Option<std::time::SystemTime>),
    run: Arc<RunnableModel<TypedFact, Box<dyn TypedOp>>>,
}

fn sessions() -> &'static Mutex<Option<Session>> {
    static S: OnceLock<Mutex<Option<Session>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

/// The model's six raw output arrays.
pub struct Raw {
    pub xyz: Vec<[f32; 3]>,
    pub rot: Vec<[f32; 4]>,
    pub f_dc: Vec<[f32; 3]>,
    pub f_rest: Vec<[f32; 3]>,
    /// Opacity as the raw logit the ply stores.
    pub opacity: Vec<f32>,
    /// Log-space scales, as the ply stores.
    pub log_scale: Vec<[f32; 3]>,
}

/// Reconstruction result: raw activations plus the render-ready splats.
pub struct Reconstruction {
    pub raw: Raw,
    pub splats: Gaussians,
    /// How many of the [`MODEL_SPLATS`] per-pixel Gaussians survived the opacity cut.
    pub kept: usize,
}

/// The image's own foreground, isolated without a segmentation model.
///
/// An alpha channel with real transparency wins (that is an already-rembg'd RGBA, and the
/// authors' preprocessing takes it as the mask). Otherwise the background is whatever
/// border-connected pixels agree with the border: flood from every edge pixel across colours
/// within [`BACKGROUND_TOLERANCE`] of the border's own colour, and everything unreached is
/// foreground. A plain product photo on white or a solid colour therefore needs no model.
/// Test-only accessor for the background heuristic (documented below).
#[doc(hidden)]
pub fn debug_mask(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    foreground_mask(rgba, w, h)
}

fn foreground_mask(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 {
        return Err("empty image".to_string());
    }
    let at = |x: usize, y: usize| -> [i32; 3] {
        let i = 4 * (y * w + x);
        [rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32]
    };
    // an alpha channel that actually cuts something out is the user's own mask
    let mut any_transparent = false;
    for i in 0..w * h {
        if rgba[4 * i + 3] == 0 {
            any_transparent = true;
        }
    }
    if any_transparent {
        return Ok((0..w * h).map(|i| if rgba[4 * i + 3] > 127 { 255 } else { 0 }).collect());
    }
    // background references: cluster the border ring's colours (16-step quantisation, top four
    // clusters) — product shots often have two backgrounds: white plus a grey fold or corner
    let mut ring: Vec<[u8; 3]> = Vec::new();
    let mut ring_px = |x: usize, y: usize| {
        let i = 4 * (y * w + x);
        ring.push([rgba[i], rgba[i + 1], rgba[i + 2]]);
    };
    for x in 0..w {
        ring_px(x, 0);
        ring_px(x, h - 1);
    }
    for y in 0..h {
        ring_px(0, y);
        ring_px(w - 1, y);
    }
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    for p in &ring {
        let key = [p[0] >> 4, p[1] >> 4, p[2] >> 4];
        *counts.entry(key).or_insert(0) += 1;
    }
    let mut refs: Vec<[u8; 3]> = counts
        .into_iter()
        .filter(|(_, n)| *n * 8 > ring.len())
        .take(4)
        .map(|(k, _)| [k[0] << 4, k[1] << 4, k[2] << 4])
        .collect();
    if refs.is_empty() {
        return Err("no background at the border: the subject reaches the frame edge".to_string());
    }
    let close_to_bg = |x: usize, y: usize| -> bool {
        let c = at(x, y);
        refs.iter().any(|r| {
            let d = ((r[0] as i32 - c[0]).pow(2) + (r[1] as i32 - c[1]).pow(2) + (r[2] as i32 - c[2]).pow(2)) as f32;
            d.sqrt() < BACKGROUND_TOLERANCE
        })
    };
    // flood the background from the border, through background-coloured pixels only:
    // a per-neighbour flood would walk any glossy gradient (adjacent pixels of a shaded object
    // are always within tolerance of each other), and a bare colour threshold would also hollow
    // out background seen through an object's holes — harmless for a compositor, wrong for a
    // reconstruction that should see a solid object.
    let mut bg = vec![0u8; w * h];
    let mut stack: Vec<usize> = Vec::new();
    let mut seed = |x: usize, y: usize| {
        let i = y * w + x;
        if bg[i] == 0 && close_to_bg(x, y) {
            bg[i] = 1;
            stack.push(i);
        }
    };
    for x in 0..w {
        seed(x, 0);
        seed(x, h - 1);
    }
    for y in 0..h {
        seed(0, y);
        seed(w - 1, y);
    }
    let mut spread = |x: usize, y: usize, stack: &mut Vec<usize>| {
        let j = y * w + x;
        if bg[j] == 0 && close_to_bg(x, y) {
            bg[j] = 1;
            stack.push(j);
        }
    };
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        if x > 0 {
            spread(x - 1, y, &mut stack);
        }
        if x + 1 < w {
            spread(x + 1, y, &mut stack);
        }
        if y > 0 {
            spread(x, y - 1, &mut stack);
        }
        if y + 1 < h {
            spread(x, y + 1, &mut stack);
        }
    }
    let fg: Vec<u8> = (0..w * h).map(|i| if bg[i] == 0 { 255 } else { 0 }).collect();
    let fg_px = fg.iter().filter(|&&v| v > 0).count();
    if fg_px * 100 < w * h {
        // under 1%: the tolerance matched everything, refuse rather than hand the model a blank
        return Err("no foreground found: pick an image with a plain background, or one with transparency".to_string());
    }
    Ok(fg)
}

/// The authors' `resize_foreground`: crop to the foreground, pad to a square, then pad again so
/// the square's foreground fills [`FOREGROUND_RATIO`], white behind everything.
fn resize_foreground(rgba: &[u8], mask: &[u8], w: usize, h: usize) -> Result<(Vec<u8>, usize, usize), String> {
    let mut x1 = w;
    let mut x2 = 0;
    let mut y1 = h;
    let mut y2 = 0;
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] > 0 {
                x1 = x1.min(x);
                x2 = x2.max(x + 1);
                y1 = y1.min(y);
                y2 = y2.max(y + 1);
            }
        }
    }
    if x1 >= x2 || y1 >= y2 {
        return Err("empty foreground".to_string());
    }
    let fw = x2 - x1;
    let fh = y2 - y1;
    let size = fw.max(fh);
    let out = (size as f32 / FOREGROUND_RATIO).ceil() as usize;
    let mut img = vec![255u8; out * out * 4];
    let ox = (out - fw) / 2;
    let oy = (out - fh) / 2;
    for y in 0..fh {
        for x in 0..fw {
            let src = 4 * ((y + y1) * w + (x + x1));
            let dst = 4 * ((y + oy) * out + (x + ox));
            let a = mask[(y + y1) * w + (x + x1)] as u32;
            for c in 0..3 {
                // the source pixel composited over white by its mask strength
                let v = rgba[src + c] as u32;
                img[dst + c] = ((v * a + 255 * (255 - a)) / 255) as u8;
            }
            img[dst + 3] = 255;
        }
    }
    Ok((img, out, out))
}

/// The model's input: NCHW, RGB in 0–1, white background, [`MODEL_RES`]².
pub fn model_input(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(format!("image over {} MB", MAX_IMAGE_BYTES >> 20));
    }
    let img = image::load_from_memory(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let mask = foreground_mask(rgba.as_raw(), w, h)?;
    let (sq, sw, sh) = resize_foreground(rgba.as_raw(), &mask, w, h)?;
    let resized = image::imageops::resize(
        &image::RgbaImage::from_raw(sw as u32, sh as u32, sq).ok_or("bad resize buffer")?,
        MODEL_RES as u32,
        MODEL_RES as u32,
        image::imageops::FilterType::Lanczos3,
    );
    let mut out = vec![0f32; 3 * MODEL_RES * MODEL_RES];
    for (i, px) in resized.as_raw().chunks_exact(4).enumerate() {
        for c in 0..3 {
            out[c * MODEL_RES * MODEL_RES + i] = px[c] as f32 / 255.0;
        }
    }
    Ok(out)
}

/// Run the reconstruction on an image file. A few seconds the first time, then cached upstream.
pub fn reconstruct(path: &Path) -> Result<Reconstruction, String> {
    let model_path = model_path();
    let meta = std::fs::metadata(&model_path).map_err(|e| format!("{}: {e}", model_path.display()))?;
    let key = (meta.len(), meta.modified().ok());
    let mut slot = sessions().lock().unwrap_or_else(PoisonError::into_inner);
    let missing = slot.as_ref().map(|s| s.key != key).unwrap_or(true);
    if missing {
        let started = std::time::Instant::now();
        let run = tract_onnx::onnx()
            .model_for_path(&model_path)
            .map_err(|e| format!("loading the reconstruction model: {e}"))?
            .with_input_fact(0, f32::fact(&[1, 1, 3, MODEL_RES, MODEL_RES]).into())
            .map_err(|e| format!("typing the reconstruction model input: {e}"))?
            .into_typed()
            .map_err(|e| format!("optimising the reconstruction model: {e:?}"))?
            .into_runnable()
            .map_err(|e| format!("planning the reconstruction model: {e}"))?;
        log::info!("gaussian splat: model loaded and optimised in {:.1?}", started.elapsed());
        *slot = Some(Session { key, run });
    }
    let session = slot.as_ref().ok_or("no reconstruction model")?;
    let input = model_input(path)?;
    let started = std::time::Instant::now();
    let tensor = Tensor::from_shape(&[1, 1, 3, MODEL_RES, MODEL_RES], &input)
        .map_err(|e| format!("bad reconstruction input: {e}"))?
        .into_tvalue();
    let handles = session
        .run
        .run(tvec![tensor])
        .map_err(|e| format!("reconstruction failed: {e}"))?;
    log::info!("gaussian splat: reconstructed in {:.1?}", started.elapsed());
    // Output order is the exporter's tuple: xyz, rotation, f_dc, f_rest, opacity, scaling.
    // Batches differ from 1 are accepted; the tail shapes are asserted so a reordered export
    // fails loudly instead of rendering nonsense.
    let n = MODEL_SPLATS;
    let want: [(usize, &[usize]); 6] = [
        (0, &[n, 3]),
        (1, &[n, 4]),
        (2, &[n, 1, 3]),
        (3, &[n, 3, 3]),
        (4, &[n, 1]),
        (5, &[n, 3]),
    ];
    if handles.len() != 6 {
        return Err(format!("unexpected reconstruction outputs: {} (expected 6)", handles.len()));
    }
    for (i, dims) in want {
        let view = handles[i].view();
        let shape = view.shape();
        let tail = shape.iter().rev().take(dims.len()).rev().copied().collect::<Vec<usize>>();
        if shape.len() != dims.len() + 1 || tail != dims {
            return Err(format!(
                "unexpected reconstruction output {i}: {shape:?} (expected (1, {dims:?}))"
            ));
        }
    }
    let grab = |i: usize| -> Result<Vec<f32>, String> {
        handles[i].view().as_slice::<f32>().map_err(|e| format!("bad output {i}: {e}")).map(<[f32]>::to_vec)
    };
    let xyz = grab(0)?;
    let rot = grab(1)?;
    let f_dc = grab(2)?;
    let f_rest = grab(3)?;
    let opacity = grab(4)?;
    let scale = grab(5)?;
    let at3 = |v: &[f32], k: usize, w: usize| [v[k * w], v[k * w + 1], v[k * w + 2]];
    let at4 = |v: &[f32], k: usize| [v[k * 4], v[k * 4 + 1], v[k * 4 + 2], v[k * 4 + 3]];
    let mut raw = Raw {
        xyz: (0..n).map(|k| at3(&xyz, k, 3)).collect(),
        rot: (0..n).map(|k| at4(&rot, k)).collect(),
        f_dc: (0..n).map(|k| at3(&f_dc, k, 3)).collect(),
        f_rest: (0..n).map(|k| at3(&f_rest, k, 3)).collect(),
        opacity: opacity.clone(),
        log_scale: (0..n).map(|k| at3(&scale, k, 3)).collect(),
    };
    // the same opacity cut as the authors' demo, so 16 384 pixels become a few thousand splats
    let keep: Vec<usize> = (0..n).filter(|&k| raw.opacity[k] > OPACITY_KEEP).collect();
    let kept = keep.len();
    if kept == 0 {
        return Err("reconstruction produced no visible Gaussians".to_string());
    }
    let pick = |v: &mut Vec<[f32; 3]>| {
        let src = std::mem::take(v);
        *v = keep.iter().filter_map(|&i| src.get(i).copied()).collect();
    };
    pick(&mut raw.xyz);
    pick(&mut raw.f_dc);
    pick(&mut raw.f_rest);
    pick(&mut raw.log_scale);
    let src_rot = std::mem::take(&mut raw.rot);
    raw.rot = keep.iter().filter_map(|&i| src_rot.get(i).copied()).collect();
    let src_op = std::mem::take(&mut raw.opacity);
    raw.opacity = keep.iter().filter_map(|&i| src_op.get(i).copied()).collect();

    // rotate the world into the renderer's canonical frame: centres, then quats
    for p in &mut raw.xyz {
        *p = [
            RECON_TO_RENDER[0].iter().zip(&*p).map(|(r, v)| *r * *v).sum(),
            RECON_TO_RENDER[1].iter().zip(&*p).map(|(r, v)| *r * *v).sum(),
            RECON_TO_RENDER[2].iter().zip(&*p).map(|(r, v)| *r * *v).sum(),
        ];
    }
    let (w1, v1) = (RECON_TO_RENDER_Q[0], [RECON_TO_RENDER_Q[1], RECON_TO_RENDER_Q[2], RECON_TO_RENDER_Q[3]]);
    for q in &mut raw.rot {
        let (w2, v2) = (q[0], [q[1], q[2], q[3]]);
        let dot = v1[0] * v2[0] + v1[1] * v2[1] + v1[2] * v2[2];
        let cr = [
            v1[1] * v2[2] - v1[2] * v2[1],
            v1[2] * v2[0] - v1[0] * v2[2],
            v1[0] * v2[1] - v1[1] * v2[0],
        ];
        *q = [
            w1 * w2 - dot,
            w1 * v2[0] + w2 * v1[0] + cr[0],
            w1 * v2[1] + w2 * v1[1] + cr[1],
            w1 * v2[2] + w2 * v1[2] + cr[2],
        ];
    }

    let splats = Gaussians {
        pos: raw.xyz.clone(),
        scale: raw.log_scale.iter().map(|s| [s[0].exp(), s[1].exp(), s[2].exp()]).collect(),
        rot: raw.rot.iter().map(|q| {
            let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-12);
            [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
        }).collect(),
        rgb: raw.f_dc.iter().map(|c| [0.5 + SH_C0 * c[0], 0.5 + SH_C0 * c[1], 0.5 + SH_C0 * c[2]]).collect(),
        alpha: raw.opacity.iter().map(|&o| 1.0 / (1.0 + (-o).exp())).collect(),
    };
    let mut s = splats;
    s.sanitise();
    Ok(Reconstruction { raw, splats: s, kept })
}

/// Write raw activations as a reference-3DGS binary ply (what the loader, Blender and the INRIA
/// tooling read).
pub fn write_ply(raw: &Raw, path: &Path) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let n = raw.xyz.len();
    let mut out = Vec::with_capacity(n * 26 * 4 + 512);
    let header = format!(
        "ply\nformat binary_little_endian 1.0\ncomment reconstructed by org.effectcraft.gaussian-splat (Splatter Image, CVPR 2024)\nelement vertex {n}\n\
         property float x\nproperty float y\nproperty float z\nproperty float nx\nproperty float ny\nproperty float nz\n\
         property float f_dc_0\nproperty float f_dc_1\nproperty float f_dc_2\n\
         property float f_rest_0\nproperty float f_rest_1\nproperty float f_rest_2\n\
         property float opacity\nproperty float scale_0\nproperty float scale_1\nproperty float scale_2\n\
         property float rot_0\nproperty float rot_1\nproperty float rot_2\nproperty float rot_3\nend_header\n"
    );
    out.extend_from_slice(header.as_bytes());
    for i in 0..n {
        for v in raw.xyz[i] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&[0.0f32.to_le_bytes(), 0.0f32.to_le_bytes(), 0.0f32.to_le_bytes()].concat());
        for v in raw.f_dc[i] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in raw.f_rest[i] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&raw.opacity[i].to_le_bytes());
        for v in raw.log_scale[i] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in raw.rot[i] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    let mut f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(&out).and_then(|_| f.flush()).map_err(|e| format!("{}: {e}", path.display()))
}

/// The ply written next to `source` when exporting.
pub fn export_path(source: &Path) -> PathBuf {
    let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("capture");
    source.with_file_name(format!("{stem}-3dgs.ply"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transparent_image_masks_by_alpha() {
        let (w, h) = (4usize, 4usize);
        let mut rgba = vec![10u8; 4 * w * h];
        for i in 0..w * h {
            rgba[4 * i + 3] = if i % 2 == 0 { 255 } else { 0 };
        }
        let mask = foreground_mask(&rgba, w, h).unwrap();
        assert_eq!(mask[0], 255);
        assert_eq!(mask[1], 0);
    }

    #[test]
    fn a_plain_background_image_masks_by_flood() {
        let (w, h) = (8usize, 8usize);
        let mut rgba = vec![255u8; 4 * w * h];
        // a red square in the middle
        for y in 3..5 {
            for x in 3..5 {
                let i = 4 * (y * w + x);
                rgba[i] = 200;
                rgba[i + 1] = 40;
                rgba[i + 2] = 30;
            }
        }
        let mask = foreground_mask(&rgba, w, h).unwrap();
        assert_eq!(mask[3 * w + 3], 255);
        assert_eq!(mask[0], 0);
    }

    #[test]
    fn an_all_background_image_is_refused() {
        let (w, h) = (8usize, 8usize);
        let rgba = vec![7u8; 4 * w * h];
        assert!(foreground_mask(&rgba, w, h).is_err(), "border-colour-everywhere image has no foreground");
    }

    #[test]
    fn resize_foreground_centres_and_pads() {
        let (w, h) = (8usize, 8usize);
        let mut rgba = vec![10u8; 4 * w * h];
        let mut mask = vec![0u8; w * h];
        for y in 3..5 {
            for x in 3..5 {
                mask[y * w + x] = 255;
                let i = 4 * (y * w + x);
                rgba[i] = 200;
            }
        }
        let (sq, sw, sh) = resize_foreground(&rgba, &mask, w, h).unwrap();
        assert_eq!(sw, sh, "square");
        // a 2 px object at ratio 0.65 -> a 4 px square, object centred, white around
        let centre = 4 * (2 * sw + 2);
        assert_eq!(sq[centre], 200);
        assert_eq!(sq[0], 255);
        assert_eq!(sq[centre + 3], 255);
    }

    #[test]
    fn the_ply_round_trips_through_the_loader() {
        let raw = Raw {
            xyz: vec![[0.1, -0.2, 0.3]],
            rot: vec![[1.0, 0.0, 0.0, 0.0]],
            f_dc: vec![[0.3, -0.1, 0.9]],
            f_rest: vec![[-0.5, 0.2, 0.1]],
            opacity: vec![1.4],
            log_scale: vec![[-2.0, -2.5, -3.0]],
        };
        let dir = std::env::temp_dir().join("gaussian-splat-ply-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("round-trip.ply");
        write_ply(&raw, &path).unwrap();
        let g = crate::loader::load(&path).unwrap();
        assert_eq!(g.len(), 1);
        assert!((g.pos[0][0] - 0.1).abs() < 1e-6);
        assert!((g.rgb[0][0] - (0.5 + SH_C0 * 0.3)).abs() < 1e-5);
        assert!((g.alpha[0] - 1.0 / (1.0 + (-1.4f32).exp())).abs() < 1e-5);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_export_path_is_next_to_the_source() {
        assert_eq!(
            export_path(Path::new("/photos/teapot.png")),
            PathBuf::from("/photos/teapot-3dgs.ply")
        );
    }

    #[test]
    fn the_recon_rotation_is_proper_and_maps_the_bases() {
        // columns are the images of the basis vectors
        let eye = col(RECON_TO_RENDER, 0);
        let right = col(RECON_TO_RENDER, 1);
        let up = col(RECON_TO_RENDER, 2);
        assert_eq!(eye, [0.0, 0.0, -1.0], "model front camera (+X) lands on the default orbit eye (-Z)");
        assert_eq!(right, [1.0, 0.0, 0.0], "model camera right lands on orbit right");
        assert_eq!(up, [0.0, -1.0, 0.0], "model world up (+Z) lands on +Y down");
        let det = RECON_TO_RENDER[0][0] * (RECON_TO_RENDER[1][1] * RECON_TO_RENDER[2][2] - RECON_TO_RENDER[1][2] * RECON_TO_RENDER[2][1])
            - RECON_TO_RENDER[0][1] * (RECON_TO_RENDER[1][0] * RECON_TO_RENDER[2][2] - RECON_TO_RENDER[1][2] * RECON_TO_RENDER[2][0])
            + RECON_TO_RENDER[0][2] * (RECON_TO_RENDER[1][0] * RECON_TO_RENDER[2][1] - RECON_TO_RENDER[1][1] * RECON_TO_RENDER[2][0]);
        assert!((det - 1.0).abs() < 1e-6, "a proper rotation, not a reflection");
        // the quaternion rotates the basis exactly like the matrix
        let q = RECON_TO_RENDER_Q;
        let turn = |v: [f32; 3]| {
            let (qw, qv) = (q[0], [q[1], q[2], q[3]]);
            let cr = [
                qv[1] * v[2] - qv[2] * v[1],
                qv[2] * v[0] - qv[0] * v[2],
                qv[0] * v[1] - qv[1] * v[0],
            ];
            let cr2 = [
                qv[1] * cr[2] - qv[2] * cr[1],
                qv[2] * cr[0] - qv[0] * cr[2],
                qv[0] * cr[1] - qv[1] * cr[0],
            ];
            let mut out = [0f32; 3];
            for i in 0..3 {
                out[i] = v[i] + 2.0 * (qw * cr[i] + cr2[i]);
            }
            out
        };
        for (v, want) in [([1.0, 0.0, 0.0], eye), ([0.0, 1.0, 0.0], right), ([0.0, 0.0, 1.0], up)] {
            let got = turn(v);
            for i in 0..3 {
                assert!((got[i] - want[i]).abs() < 1e-5, "quat {v:?} -> {got:?}, want {want:?}");
            }
        }
    }

    fn col(m: [[f32; 3]; 3], c: usize) -> [f32; 3] {
        [m[0][c], m[1][c], m[2][c]]
    }
}
