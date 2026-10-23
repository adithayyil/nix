//! Times the renderer on a synthetic capture: `cargo run --release -p effectcraft-gaussian-splat
//! --example bench_splat -- 1000000 1920 1080`.

use std::time::Instant;

use effectcraft_gaussian_splat::camera::{Camera, Up};
use effectcraft_gaussian_splat::loader::Gaussians;
use effectcraft_gaussian_splat::render::{Frame, Options, render_over};

fn main() {
    let mut a = std::env::args().skip(1);
    let n: usize = a.next().and_then(|s| s.parse().ok()).unwrap_or(500_000);
    let w: usize = a.next().and_then(|s| s.parse().ok()).unwrap_or(1920);
    let h: usize = a.next().and_then(|s| s.parse().ok()).unwrap_or(1080);
    let mut g = Gaussians::default();
    let side = (n as f32).cbrt();
    for i in 0..n {
        let f = i as f32;
        // a fuzzy ball, so every splat is on screen and overlapping: the worst case for a raster
        let r = (f * 0.61803398875).fract().sqrt() * 0.6;
        let (theta, phi) = (f * 2.399_963_2, (f * 0.754_877_7).fract() * std::f32::consts::TAU);
        let p = [r * phi.cos() * theta.sin(), r * phi.sin(), r * theta.cos()];
        g.pos.push(p);
        g.scale.push([0.35 / side, 0.35 / side, 0.35 / side]);
        g.rot.push([1.0, 0.0, 0.0, 0.0]);
        g.rgb.push([0.8, 0.6, 0.4]);
        g.alpha.push(0.4);
    }
    let cam = Camera { yaw: 20.0, pitch: 12.0, fov_y: 45.0, up: Up::YUp, ..Camera::default() }.framed(g.centre(), g.extent());
    let f = Frame::from_fov(w, h, cam.fov_y);
    let mut buf = vec![[0.0f32; 4]; w * h];
    for pass in 0..4 {
        let t = Instant::now();
        let st = render_over(&g, &cam, &f, &Options::default(), &mut buf).expect("render");
        let ms = t.elapsed().as_secs_f64() * 1e3;
        println!("pass {pass}: {n} splats, {} drawn, {w}×{h}, {ms:.1} ms", st.drawn);
    }
}
