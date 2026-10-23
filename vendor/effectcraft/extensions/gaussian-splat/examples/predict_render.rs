use effectcraft_gaussian_splat::camera::{Camera, Up};
use effectcraft_gaussian_splat::predict;
use effectcraft_gaussian_splat::render::{Frame, Options, render_over};

fn main() {
    let path = std::env::args().nth(1).expect("image path");
    let rec = predict::reconstruct(std::path::Path::new(&path)).expect("reconstruct");
    let g = &rec.splats;
    let (w, h) = (720usize, 720usize);
    let cam = Camera {
        target: g.centre(),
        yaw: 0.0,
        pitch: 0.0,
        roll: 0.0,
        distance: 0.0,
        fov_y: 45.0,
        pan: [0.0, 0.0],
        up: Up::YDown,
    };
    let cam = cam.framed(g.centre(), g.extent());
    let frame = Frame { width: w, height: h, cx: (w / 2) as f32, cy: (h / 2) as f32, focal: (h as f32 * 0.5) / (22.5f32).to_radians().tan() };
    let opts = Options { mip: false, ..Options::default() };
    let mut px = vec![[0f32; 4]; w * h];
    let stats = render_over(g, &cam, &frame, &opts, &mut px).expect("render");
    println!("drawn {} of {} projected", stats.drawn, stats.projected);
    // write PPM (gamma 2.2)
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in &px {
        for c in 0..3 {
            let v = ((p[c].clamp(0.0, 1.0)).powf(1.0 / 2.2) * 255.0) as u8;
            ppm.push(v);
        }
    }
    let out = std::env::args().nth(2).unwrap_or_else(|| "/tmp/splat_predict.png".into());
    std::fs::write(&out, &ppm[0..]).unwrap();
    println!("wrote {}", out);
}
