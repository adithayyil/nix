//! The bundled Gaussian Splat extension in a full session: a capture written the way the 3DGS
//! reference implementation writes it, applied by id to a layer (with the file chosen through the
//! plug-in API's file parameter), rendered and inspected.

use std::path::PathBuf;

use effectcraft_engine::Session;
use effectcraft_engine::time::Tick;
use serde_json::json;

/// A tiny capture: a red splat at the origin and a green one 20 cm along +X, written as an ascii
/// ply with the reference implementation's property names and raw (pre-activation) values.
fn write_capture() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ec-gsplat-host-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("one.ply");
    let body = "\
ply
format ascii 1.0
element vertex 2
property float x
property float y
property float z
property float nx
property float ny
property float nz
property float f_dc_0
property float f_dc_1
property float f_dc_2
property float opacity
property float scale_0
property float scale_1
property float scale_2
property float rot_0
property float rot_1
property float rot_2
property float rot_3
end_header
0 0 0 0 0 0 5 -20 -20 8 -3.0 -3.0 -3.0 1 0 0 0
0.2 0 0 0 0 0 -20 5 -20 8 -3.0 -3.0 -3.0 1 0 0 0
";
    std::fs::write(&path, body).expect("write capture");
    path
}

fn setup() -> (Session, u64) {
    let mut s = effectcraft_host::session();
    s.execute("comp.new", json!({"name": "GS", "width": 64, "height": 48, "duration": 1})).unwrap();
    let l = s.execute("layer.newSolid", json!({"color": [0.0, 0.0, 0.0], "width": 64, "height": 48})).unwrap()["layer"].as_u64().unwrap();
    (s, l)
}

#[test]
fn the_bundled_extension_is_listed_with_a_file_parameter() {
    let mut s = effectcraft_host::session();
    let list = s.execute("effect.plugins.list", json!({})).unwrap();
    let gs = list["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "org.effectcraft.gaussian-splat")
        .unwrap_or_else(|| panic!("gaussian splat not listed: {list}"));
    assert_eq!(gs["category"], "3D Channel");
    let params = gs["params"].as_array().unwrap();
    assert!(params.iter().any(|p| p == "file"), "{gs}");
    // It is an ordinary effect: found by name, applied by id.
    let found = s.execute("effect.list", json!({"filter": "gaussian splat"})).unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
}

#[test]
fn a_capture_renders_into_the_layer() {
    let capture = write_capture();
    let (mut s, l) = setup();
    s.execute("effect.apply", json!({"layer": l, "effect": "org.effectcraft.gaussian-splat"})).unwrap();
    let px = |s: &Session| {
        let cid = s.active_comp_id().unwrap();
        s.render(cid, Tick::ZERO, Default::default())
    };
    // before choosing a file the effect leaves the frame alone (a black solid)
    let img = px(&s);
    assert!(img.get(32, 24)[3] > 0.9 && img.get(32, 24)[0] < 0.01, "{:?}", img.get(32, 24));

    s.execute("prop.set", json!({"layer": l, "path": "effects/#1/file", "value": capture.to_string_lossy()})).unwrap();
    // frame it explicitly so the test does not depend on auto-framing
    s.execute("prop.set", json!({"layer": l, "path": "effects/#1/distance", "value": 0.5})).unwrap();
    // the red channel finds the red splat, the green channel the green one
    let peak_x = |img: &effectcraft_engine::render::Image, channel: usize| {
        let mut best = (0i64, -1.0f32);
        for (i, p) in img.data.iter().enumerate() {
            if p[channel] > best.1 {
                best = ((i % img.width as usize) as i64, p[channel]);
            }
        }
        best
    };
    let img = px(&s);
    let (red_x, red_peak) = peak_x(&img, 0);
    let (green_x, green_peak) = peak_x(&img, 1);
    assert!(red_peak > 0.5 && green_peak > 0.5, "both splats drawn: {red_peak} {green_peak}");
    assert!(green_x > red_x + 5, "the +X splat draws to the right of the origin: {red_x} vs {green_x}");
    let c = img.get(red_x, 24);
    assert!(c[0] <= c[3] + 1e-4, "premultiplied: {c:?}");
    // the orbit camera moves them: 40° of yaw swings the pair across the frame
    s.execute("prop.set", json!({"layer": l, "path": "effects/#1/yaw", "value": 40})).unwrap();
    let img2 = px(&s);
    let (red_x2, red_peak2) = peak_x(&img2, 0);
    let (green_x2, _) = peak_x(&img2, 1);
    assert!(red_peak2 > 0.5, "still drawn after the orbit: {red_peak2}");
    // rotating about the pair's midpoint foreshortens their separation, which is the parallax
    // a capture has to show for an orbit to read as an orbit
    let (sep0, sep1) = ((green_x - red_x).abs(), (green_x2 - red_x2).abs());
    assert!((sep0 - sep1).abs() > 3, "yaw foreshortened the pair: {sep0} -> {sep1}");
}

#[test]
fn a_broken_capture_leaves_the_frame_unchanged() {
    let dir = std::env::temp_dir().join(format!("ec-gsplat-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let bad = dir.join("bad.ply");
    std::fs::write(&bad, b"not a capture").expect("write");
    let (mut s, l) = setup();
    s.execute("effect.apply", json!({"layer": l, "effect": "org.effectcraft.gaussian-splat"})).unwrap();
    s.execute("prop.set", json!({"layer": l, "path": "effects/#1/file", "value": bad.to_string_lossy()})).unwrap();
    let cid = s.active_comp_id().unwrap();
    let img = s.render(cid, Tick::ZERO, Default::default());
    let c = img.get(32, 24);
    assert!(c[0] < 0.01 && c[3] > 0.9, "the solid survives a bad capture: {c:?}");
}
