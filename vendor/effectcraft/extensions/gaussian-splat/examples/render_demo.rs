//! Renders a synthetic capture to a PPM so the whole pipeline can be looked at, not just asserted.
//!
//! ```sh
//! cargo run -p effectcraft-gaussian-splat --example render_demo -- /tmp/splat.ppm
//! ```

use effectcraft_gaussian_splat::camera::{Camera, Up};
use effectcraft_gaussian_splat::loader::Gaussians;
use effectcraft_gaussian_splat::render::{Blend, Frame, Options, render_over};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/splat.ppm".to_string());
    let (w, h) = (480usize, 320usize);
    let mut g = Gaussians::default();
    // A torus has curvature and self-occlusion, so a wrong covariance or a wrong depth order is
    // immediately visible.
    let (r_major, r_minor) = (0.55f32, 0.22f32);
    let (n_u, n_v) = (300, 200);
    for i in 0..n_u {
        let u = i as f32 / n_u as f32 * std::f32::consts::TAU;
        for j in 0..n_v {
            let v = j as f32 / n_v as f32 * std::f32::consts::TAU;
            let p = [(r_major + r_minor * v.cos()) * u.cos(), r_minor * v.sin(), (r_major + r_minor * v.cos()) * u.sin()];
            let n = [v.cos() * u.cos(), v.sin(), v.cos() * u.sin()];
            let lambert = 0.25 + 0.75 * (n[1] * 0.6 + n[2] * 0.4).max(0.0);
            g.pos.push(p);
            g.scale.push([0.012, 0.004, 0.004]);
            g.rot.push([1.0, 0.0, 0.0, 0.0]);
            g.rgb.push([lambert * 0.95, lambert * 0.55, lambert * 0.28]);
            g.alpha.push(0.75);
        }
    }
    for (i, p) in [[0.0, 0.35, 0.0], [-0.3, -0.25, 0.25], [0.35, -0.2, -0.3]].iter().enumerate() {
        g.pos.push(*p);
        g.scale.push([0.03; 3]);
        g.rot.push([1.0, 0.0, 0.0, 0.0]);
        g.rgb.push([[0.2, 0.6, 1.0], [1.0, 0.9, 0.2], [0.3, 1.0, 0.5]][i]);
        g.alpha.push(0.9);
    }

    let cam = Camera { yaw: 35.0, pitch: 22.0, fov_y: 40.0, up: Up::YUp, ..Camera::default() }.framed(g.centre(), g.extent());
    let mut buf = vec![[0.02f32, 0.022, 0.03, 1.0]; w * h];
    let f = Frame::from_fov(w, h, cam.fov_y);
    let opts = Options { blend: Blend::Over, budget: 400_000, ..Options::default() };
    let st = render_over(&g, &cam, &f, &opts, &mut buf).expect("render");

    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in &buf {
        for k in 0..3 {
            let a = p[3].clamp(0.0, 1.0);
            let v = if a > 1e-4 { p[k] / a } else { 0.0 };
            ppm.push((v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
        }
    }
    std::fs::write(&out, ppm).expect("write ppm");
    println!("{} splats, {} drawn -> {out}", st.total, st.drawn);
}
