//! Rendering: EWA projection, a screen-space budget, a front-to-back depth sort, and a striped
//! parallel rasterizer that composites premultiplied alpha into the layer's buffer.
//!
//! The order of operations is the one the papers validate:
//!
//! 1. camera-space covariance `Σ' = W Σ Wᵀ`, where `Σ = R S Sᵀ Rᵀ` from the splat's quaternion
//!    and scales; optionally plus an isotropic 3D smoothing term (Mip-Splatting eq. 9);
//! 2. projection `Σ₂D = J Σ' Jᵀ` with the Jacobian `J` of the perspective divide at the
//!    splat's centre (EWA; 3DGS eq. 4). A 3D Gaussian is not a 2D Gaussian after perspective, so
//!    this is a local affine approximation — exact at the centre, best for small splats;
//! 3. the 2D Mip filter `Σ₂D += s·I` and the amplitude correction `√(det Σ / det(Σ + sI))`
//!    (Mip-Splatting eq. 10). Without it, a splat smaller than a pixel keeps its peak alpha and
//!    a zoomed-out capture glows and crawls. This is the difference between a compositor
//!    element and a research viewer;
//! 4. alpha compositing front to back, `C = Σ cᵢ αᵢ ∏_{j<i}(1−αⱼ)`, stopping once a pixel is
//!    opaque.
//!
//! There is no tile sort: the sort is by camera depth, once per frame, and the raster walks
//! screen stripes in parallel (rows are disjoint, so the result is deterministic). With a
//! screen-space budget of a few hundred thousand splats that is fast enough for preview and
//! exact enough for delivery; `Stats` reports what the budget dropped so a user can see it.

use rayon::prelude::*;

use crate::camera::Camera;
use crate::loader::Gaussians;

/// How the rendered splats combine with what is already in the layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// In front of the layer's existing pixels.
    #[default]
    Over,
    /// Behind them.
    Behind,
    /// Added to them (glow, sparks, additive volumetrics).
    Add,
    /// Replaces them, with the splats' own alpha.
    Replace,
}

impl Blend {
    pub fn from_index(i: u32) -> Blend {
        match i {
            1 => Blend::Behind,
            2 => Blend::Add,
            3 => Blend::Replace,
            _ => Blend::Over,
        }
    }
}

/// The image plane: size in pixels, principal point, and focal length in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub cx: f32,
    pub cy: f32,
    pub focal: f32,
}

impl Frame {
    /// A frame of `width × height` with the principal point at its centre and a vertical field
    /// of view (the horizontal one follows from the aspect).
    pub fn from_fov(width: usize, height: usize, fov_y_deg: f32) -> Frame {
        let fov = fov_y_deg.clamp(1.0, 179.0).to_radians();
        let focal = (height as f32 * 0.5) / (fov * 0.5).tan();
        Frame { width, height, cx: width as f32 * 0.5, cy: height as f32 * 0.5, focal }
    }
}

/// What a render may and may not do.
#[derive(Clone, Debug)]
pub struct Options {
    /// The most splats drawn in one frame (the rest are dropped by projected importance).
    pub budget: usize,
    /// Multiplier on every splat's scale.
    pub size: f32,
    /// Multiplier on every splat's opacity.
    pub opacity: f32,
    /// Multiplier on every splat's colour (an exposure control).
    pub exposure: f32,
    /// Apply the 2D Mip filter (recommended; off reproduces the plain 3DGS dilation look).
    pub mip: bool,
    /// The footprint the Mip filter covers, in pixels (1 = one pixel).
    pub mip_px: f32,
    /// Isotropic 3D smoothing sigma, in the capture's units (0 = off).
    pub blur: f32,
    /// Splats nearer than this to the camera are dropped.
    pub near: f32,
    pub blend: Blend,
}

impl Default for Options {
    fn default() -> Self {
        Options { budget: 400_000, size: 1.0, opacity: 1.0, exposure: 1.0, mip: true, mip_px: 1.0, blur: 0.0, near: 1e-5, blend: Blend::Over }
    }
}

/// What one frame did, for the status line and for tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Splats in the capture.
    pub total: usize,
    /// Splats that survived projection and culling.
    pub projected: usize,
    /// Splats actually rasterized (after the budget).
    pub drawn: usize,
    /// True when the budget dropped splats.
    pub budget_hit: bool,
}

/// One projected splat, ready to rasterize.
struct Draw {
    z: f32,
    /// Conic (inverse 2D covariance): the exponent is `½·(a·dx² + 2b·dx·dy + c·dy²)`.
    a: f32,
    b: f32,
    c: f32,
    x: f32,
    y: f32,
    r: f32,
    /// Colour already multiplied by the effective alpha.
    rgb: [f32; 3],
    alpha: f32,
    importance: f32,
}

fn quat_matrix(q: [f32; 4]) -> [[f32; 3]; 3] {
    let (w, x, y, z) = (q[0], q[1], q[2], q[3]);
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// Render `g` into `dst` (premultiplied RGBA `f32`, row-major `frame.width × frame.height`).
pub fn render_over(g: &Gaussians, cam: &Camera, frame: &Frame, opts: &Options, dst: &mut [[f32; 4]]) -> Result<Stats, String> {
    let (w, h) = (frame.width, frame.height);
    if w == 0 || h == 0 {
        return Err("frame has no pixels".to_string());
    }
    if dst.len() != w.saturating_mul(h) {
        return Err(format!("buffer is {} pixels for a {w}×{h} frame", dst.len()));
    }
    if !frame.focal.is_finite() || frame.focal <= 0.0 || !frame.cx.is_finite() || !frame.cy.is_finite() {
        return Err("the camera has no usable focal length".to_string());
    }
    let mut stats = Stats { total: g.len(), ..Stats::default() };
    if g.is_empty() {
        return Ok(stats);
    }

    let (right, up, forward, eye) = cam.placement();
    let view = [[right[0], right[1], right[2]], [-up[0], -up[1], -up[2]], [forward[0], forward[1], forward[2]]];
    let focal = frame.focal;
    // The Mip filter's footprint, or — with it off — the 3DGS screen-space dilation constant
    // (their rasterizer adds 0.3 to the 2D covariance's diagonal), which is what makes an
    // under-sampled capture glitter and glow.
    let mip2 = if opts.mip { (opts.mip_px.max(0.0)).powi(2) } else { 0.3 };
    let blur2 = (opts.blur.max(0.0)).powi(2);
    let size_mul = opts.size.max(0.0);
    let opacity = opts.opacity.clamp(0.0, 1.0);
    let exposure = opts.exposure.max(0.0);
    let min_alpha = 1.0 / 1024.0;

    // A conservative sphere/frustum test, so a capture that mostly sits off-screen (the normal
    // case when a user has zoomed in) does not pay for the full covariance projection. The bound
    // is the largest scale times 1.5 plus the smoothing radius, so a splat that could still touch
    // the frame is never dropped by it.
    let tan_x = frame.cx.max(1.0) / focal;
    let tan_y = frame.cy.max(1.0) / focal;

    let mut draws: Vec<Draw> = Vec::with_capacity(g.len().min(opts.budget.max(1)));
    for i in 0..g.len() {
        let p = g.pos[i];
        let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
        let (x, y, z) = (
            right[0] * d[0] + right[1] * d[1] + right[2] * d[2],
            -(up[0] * d[0] + up[1] * d[1] + up[2] * d[2]),
            forward[0] * d[0] + forward[1] * d[1] + forward[2] * d[2],
        );
        if !(z > opts.near) || !z.is_finite() {
            continue;
        }
        let bound = (g.scale[i][0].max(g.scale[i][1]).max(g.scale[i][2]) * size_mul).max(0.0) * 1.5 + opts.blur.max(0.0);
        if z + bound < opts.near || x.abs() - bound > tan_x * (z + bound) || y.abs() - bound > tan_y * (z + bound) {
            continue;
        }
        let q = quat_matrix(g.rot[i]);
        // Σ_world = R_q diag(s²) R_qᵀ, then rotated into camera space: M = W · R_q, scaled.
        let s = g.scale[i];
        let sx = (s[0] * size_mul).max(0.0);
        let sy = (s[1] * size_mul).max(0.0);
        let sz = (s[2] * size_mul).max(0.0);
        let mut m = [[0.0f32; 3]; 3];
        for row in 0..3 {
            for col in 0..3 {
                m[row][col] = view[row][0] * q[0][col] + view[row][1] * q[1][col] + view[row][2] * q[2][col];
            }
        }
        // Σ_cam[r][c] = Σ_k M[r][k]·s_k²·M[c][k]
        let s2 = [sx * sx, sy * sy, sz * sz];
        let mut cov = [[0.0f32; 3]; 3];
        for r in 0..3 {
            for c2 in 0..3 {
                cov[r][c2] = m[r][0] * s2[0] * m[c2][0] + m[r][1] * s2[1] * m[c2][1] + m[r][2] * s2[2] * m[c2][2];
            }
        }
        if blur2 > 0.0 {
            for k in 0..3 {
                cov[k][k] += blur2;
            }
        }
        // J = [[f/z, 0, -f·x/z²], [0, f/z, -f·y/z²]]
        let inv_z = 1.0 / z;
        let j = [[focal * inv_z, 0.0, -focal * x * inv_z * inv_z], [0.0, focal * inv_z, -focal * y * inv_z * inv_z]];
        // B = J Σ (2×3), Σ₂D = B Jᵀ (2×2)
        let mut b = [[0.0f32; 3]; 2];
        for row in 0..2 {
            for k in 0..3 {
                b[row][k] = j[row][0] * cov[0][k] + j[row][1] * cov[1][k] + j[row][2] * cov[2][k];
            }
        }
        let mut s00 = b[0][0] * j[0][0] + b[0][1] * j[0][1] + b[0][2] * j[0][2];
        let s01 = b[0][0] * j[1][0] + b[0][1] * j[1][1] + b[0][2] * j[1][2];
        let mut s11 = b[1][0] * j[1][0] + b[1][1] * j[1][1] + b[1][2] * j[1][2];
        if !(s00 > 0.0) || !(s11 > 0.0) || !s00.is_finite() || !s11.is_finite() || !s01.is_finite() {
            continue;
        }
        // The Mip filter adds a pixel footprint and rescales the peak so the splat carries the
        // energy its true size can deliver (Mip-Splatting eq. 10): without the `amplitude` term a
        // sub-pixel splat keeps a full-strength peak and the capture glows when it is zoomed out.
        let det_pre = (s00 * s11 - s01 * s01).max(0.0);
        let floor = mip2.max(1e-8);
        s00 += floor;
        s11 += floor;
        let det = s00 * s11 - s01 * s01;
        if !(det > 1e-20) || !det.is_finite() {
            continue;
        }
        let amplitude = if opts.mip {
            // the 3DGS dilation constant keeps its peak: only the Mip filter conserves energy
            (det_pre / det).max(0.0).sqrt().min(1.0)
        } else {
            1.0
        };
        let lambda_max = 0.5 * (s00 + s11) + (((s00 - s11) * 0.5).powi(2) + s01 * s01).sqrt();
        if !(lambda_max > 0.0) || !lambda_max.is_finite() {
            continue;
        }
        // No radius cap: the raster's bounding box is clipped to the frame and to each stripe, so
        // even a splat that covers the whole image costs at most one pass over it. Capping the
        // radius instead would silently cut a large splat's edge off.
        let r = 3.0 * lambda_max.sqrt();
        if !(r > 0.0) {
            continue;
        }
        let alpha_eff = (g.alpha[i] * opacity * amplitude).clamp(0.0, 1.0);
        if alpha_eff < min_alpha {
            continue;
        }
        let xp = frame.cx + focal * x * inv_z;
        let yp = frame.cy + focal * y * inv_z;
        if !xp.is_finite() || !yp.is_finite() {
            continue;
        }
        if xp + r < 0.0 || xp - r > w as f32 || yp + r < 0.0 || yp - r > h as f32 {
            continue;
        }
        let inv_det = 1.0 / det;
        let c = g.rgb[i];
        let rgb = [c[0].max(0.0) * exposure * alpha_eff, c[1].max(0.0) * exposure * alpha_eff, c[2].max(0.0) * exposure * alpha_eff];
        draws.push(Draw { z, a: s11 * inv_det, b: -s01 * inv_det, c: s00 * inv_det, x: xp, y: yp, r, rgb, alpha: alpha_eff, importance: alpha_eff * r * r });
    }
    stats.projected = draws.len();
    if draws.is_empty() {
        return Ok(stats);
    }
    if draws.len() > opts.budget.max(1) {
        let keep = opts.budget.max(1);
        draws.select_nth_unstable_by(keep - 1, |a, b| b.importance.total_cmp(&a.importance));
        draws.truncate(keep);
        stats.budget_hit = true;
    }
    draws.sort_unstable_by(|a, b| a.z.total_cmp(&b.z));
    stats.drawn = draws.len();

    // Stripes of rows, one per thread: disjoint writes, so the frame is deterministic.
    let threads = rayon::current_num_threads().clamp(1, 32);
    let stripes = threads.min(h);
    let rows_per = h.div_ceil(stripes).max(1);
    dst.par_chunks_mut(rows_per * w).enumerate().for_each(|(s, band)| {
        let y0 = s * rows_per;
        let rows = band.len() / w;
        if rows == 0 {
            return;
        }
        let mut trans = vec![1.0f32; rows * w];
        let mut acc = vec![[0.0f32; 3]; rows * w];
        for d in &draws {
            let top = (d.y - d.r).floor().max(y0 as f32);
            let bot = (d.y + d.r).ceil().min((y0 + rows) as f32 - 1.0);
            if bot < top {
                continue;
            }
            let left = (d.x - d.r).floor().max(0.0);
            let right_ = (d.x + d.r).ceil().min(w as f32 - 1.0);
            if right_ < left {
                continue;
            }
            let (l, r) = (left as usize, right_ as usize);
            for py in (top as usize)..=(bot as usize) {
                let row = py - y0;
                let dy = py as f32 + 0.5 - d.y;
                let base = row * w;
                for px in l..=r {
                    let idx = base + px;
                    let t = trans[idx];
                    if t < 1.0 / 1024.0 {
                        continue;
                    }
                    let dx = px as f32 + 0.5 - d.x;
                    let q = d.a * dx * dx + 2.0 * d.b * dx * dy + d.c * dy * dy;
                    if q > 9.0 {
                        continue;
                    }
                    let a = d.alpha * (-0.5 * q).exp();
                    if a < 1.0 / 1024.0 {
                        continue;
                    }
                    let wgt = t * a;
                    let px_out = &mut band[idx];
                    for k in 0..3 {
                        acc[idx][k] += wgt * d.rgb[k];
                    }
                    trans[idx] = t * (1.0 - a);
                    let _ = px_out;
                }
            }
        }
        for i in 0..band.len() {
            let src_a = (1.0 - trans[i]).clamp(0.0, 1.0);
            let src = [acc[i][0], acc[i][1], acc[i][2], src_a];
            let d = &mut band[i];
            let out = match opts.blend {
                Blend::Over => {
                    let k = 1.0 - src_a;
                    [src[0] + d[0] * k, src[1] + d[1] * k, src[2] + d[2] * k, src[3] + d[3] * k]
                }
                Blend::Behind => {
                    let k = 1.0 - d[3];
                    [d[0] + src[0] * k, d[1] + src[1] * k, d[2] + src[2] * k, d[3] + src[3] * k]
                }
                Blend::Add => [d[0] + src[0], d[1] + src[1], d[2] + src[2], d[3].max(src[3])],
                Blend::Replace => src,
            };
            *d = [out[0].max(0.0), out[1].max(0.0), out[2].max(0.0), out[3].clamp(0.0, 1.0)];
        }
    });
    Ok(stats)
}

/// The distance that fits a capture's bounds in the camera's vertical field of view.
pub fn fit_distance(g: &Gaussians, fov_y_deg: f32) -> f32 {
    let extent = g.extent();
    if !(extent > 0.0) {
        return 1.0;
    }
    let half = (fov_y_deg.clamp(1.0, 179.0) * 0.5).to_radians();
    (extent * 0.5 / half.tan() * 0.75).max(1e-4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Camera, Up};

    fn one_splat(pos: [f32; 3], scale: f32, rgb: [f32; 3], alpha: f32) -> Gaussians {
        Gaussians { pos: vec![pos], scale: vec![[scale; 3]], rot: vec![[1.0, 0.0, 0.0, 0.0]], rgb: vec![rgb], alpha: vec![alpha] }
    }

    fn buf(w: usize, h: usize) -> Vec<[f32; 4]> {
        vec![[0.0; 4]; w * h]
    }

    /// A camera looking down +Z from `distance` in front of the origin, capture up = +Y.
    fn cam(distance: f32, fov: f32) -> Camera {
        Camera { distance, fov_y: fov, up: Up::YUp, ..Camera::default() }
    }

    #[test]
    fn a_splat_at_the_target_lands_in_the_middle() {
        // The camera sits on +Z looking toward -Z, so a splat at the origin is straight ahead.
        let g = one_splat([0.0, 0.0, 0.0], 0.05, [1.0, 0.5, 0.25], 1.0);
        let mut d = buf(64, 48);
        let f = Frame::from_fov(64, 48, 45.0);
        let st = render_over(&g, &cam(2.0, 45.0), &f, &Options::default(), &mut d).expect("render");
        assert_eq!(st.drawn, 1, "{st:?}");
        let c = d[24 * 64 + 32];
        assert!(c[3] > 0.5, "centre alpha {c:?}");
        assert!(c[0] > c[1] && c[1] > c[2], "colour order kept: {c:?}");
        // premultiplied: rgb never exceeds alpha
        assert!(c[0] <= c[3] + 1e-5, "{c:?}");
        assert_eq!(d[0], [0.0; 4], "corner untouched");
    }

    #[test]
    fn a_splat_to_the_right_lands_right_of_centre() {
        let g = one_splat([0.5, 0.0, 0.0], 0.05, [1.0, 1.0, 1.0], 1.0);
        let mut d = buf(64, 48);
        let f = Frame::from_fov(64, 48, 45.0);
        render_over(&g, &cam(2.0, 45.0), &f, &Options::default(), &mut d).expect("render");
        let nonempty: Vec<usize> = (0..d.len()).filter(|&i| d[i][3] > 0.1).collect();
        assert!(!nonempty.is_empty());
        let xs: Vec<usize> = nonempty.iter().map(|i| i % 64).collect();
        assert!(xs.iter().all(|&x| x > 32), "{xs:?}");
    }

    #[test]
    fn the_near_splat_wins() {
        // Two opaque splats on the same pixel: the nearer one is drawn over the farther one.
        let near_z = 1.0; // nearer to the camera at +Z distance 3
        let g = Gaussians {
            pos: vec![[0.0, 0.0, near_z], [0.0, 0.0, -1.0]],
            scale: vec![[0.2; 3], [0.2; 3]],
            rot: vec![[1.0, 0.0, 0.0, 0.0]; 2],
            rgb: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            alpha: vec![1.0, 1.0],
        };
        let mut d = buf(32, 32);
        let f = Frame::from_fov(32, 32, 45.0);
        // the Mip filter dims a 3-pixel splat by ~10%; order is what this test is about
        let o = Options { mip: false, ..Options::default() };
        render_over(&g, &cam(3.0, 45.0), &f, &o, &mut d).expect("render");
        let c = d[16 * 32 + 16];
        assert!(c[0] > 0.9 && c[2] < 0.1, "near red should cover far blue: {c:?}");
    }

    #[test]
    fn the_mip_filter_dims_a_subpixel_splat_instead_of_brightening_it() {
        // A splat far below one pixel. With the Mip filter its energy is rescaled to what the
        // pixel can actually receive (Mip-Splatting's amplitude term); with the 3DGS dilation
        // constant its peak is kept and the total alpha is inflated — the glow/glitter artefact.
        // σ ≈ 0.13 px at this distance: a quarter-resolution preview of a capture whose splats
        // are about a pixel at full size
        let g = one_splat([0.0, 0.0, 0.0], 0.013, [1.0, 1.0, 1.0], 1.0);
        let f = Frame::from_fov(64, 64, 45.0);
        let mut on = buf(64, 64);
        let mut off = buf(64, 64);
        render_over(&g, &cam(5.0, 45.0), &f, &Options { mip: true, ..Options::default() }, &mut on).expect("render");
        render_over(&g, &cam(5.0, 45.0), &f, &Options { mip: false, ..Options::default() }, &mut off).expect("render");
        let total = |b: &[[f32; 4]]| b.iter().map(|p| p[3]).sum::<f32>();
        let (on_t, off_t) = (total(&on), total(&off));
        assert!(on_t > 0.0 && off_t > 0.0, "{on_t} {off_t}");
        assert!(on_t < off_t, "the filtered splat carries less alpha: {on_t} vs {off_t}");
    }

    #[test]
    fn the_budget_keeps_the_most_visible_splats() {
        let mut g = one_splat([0.0, 0.0, 0.0], 0.2, [1.0, 0.0, 0.0], 1.0);
        // a second splat inside the frame, far smaller and fainter: it must lose to the big one
        g.pos.push([0.3, 0.3, 0.0]);
        g.scale.push([0.004; 3]);
        g.rot.push([1.0, 0.0, 0.0, 0.0]);
        g.rgb.push([0.0, 1.0, 0.0]);
        g.alpha.push(0.2);
        let mut d = buf(48, 48);
        let f = Frame::from_fov(48, 48, 45.0);
        let o = Options { budget: 1, mip: false, ..Options::default() };
        let st = render_over(&g, &cam(2.0, 45.0), &f, &o, &mut d).expect("render");
        assert!(st.budget_hit && st.drawn == 1, "{st:?}");
        let c = d[24 * 48 + 24];
        assert!(c[0] > 0.3, "the big red splat is the one kept: {c:?}");
    }

    #[test]
    fn blend_modes_compose_against_existing_pixels() {
        let g = one_splat([0.0, 0.0, 0.0], 0.3, [1.0, 0.0, 0.0], 1.0);
        let f = Frame::from_fov(16, 16, 45.0);
        let base = [1.0f32, 1.0, 1.0, 1.0];
        let run = |blend| {
            let mut d = vec![base; 16 * 16];
            let o = Options { blend, mip: false, ..Options::default() };
            render_over(&g, &cam(2.0, 45.0), &f, &o, &mut d).expect("render");
            d[8 * 16 + 8]
        };
        assert!(run(Blend::Over)[0] > 0.9 && run(Blend::Over)[1] < 0.1, "over: red wins");
        assert!(run(Blend::Behind)[1] > 0.9, "behind: the opaque layer stays");
        assert!(run(Blend::Add)[0] > 0.9 && run(Blend::Add)[1] > 0.9, "add: both");
    }

    #[test]
    fn rendering_is_deterministic() {
        let mut g = Gaussians::default();
        for i in 0..500 {
            let f = i as f32 * 0.01;
            g.pos.push([(f * 3.0).sin() * 0.5, (f * 2.0).cos() * 0.5, (f * 5.0).sin() * 0.5]);
            g.scale.push([0.03, 0.02, 0.01]);
            g.rot.push([1.0, 0.0, 0.0, 0.0]);
            g.rgb.push([0.5, 0.4, 0.3]);
            g.alpha.push(0.5);
        }
        let f = Frame::from_fov(80, 60, 50.0);
        let mut a = buf(80, 60);
        let mut b = buf(80, 60);
        let o = Options::default();
        render_over(&g, &cam(2.5, 50.0), &f, &o, &mut a).expect("render");
        render_over(&g, &cam(2.5, 50.0), &f, &o, &mut b).expect("render");
        assert_eq!(a, b);
    }

    #[test]
    fn bad_geometry_is_an_error_not_a_panic() {
        let g = one_splat([0.0; 3], 0.1, [1.0; 3], 1.0);
        let cam = Camera::default();
        assert!(render_over(&g, &cam, &Frame { width: 0, height: 4, cx: 0.0, cy: 0.0, focal: 10.0 }, &Options::default(), &mut []).is_err());
        let f = Frame::from_fov(4, 4, 45.0);
        let mut d = vec![[0.0f32; 4]; 3];
        assert!(render_over(&g, &cam, &f, &Options::default(), &mut d).is_err());
        let bad = Frame { width: 4, height: 4, cx: 2.0, cy: 2.0, focal: 0.0 };
        let mut d = buf(4, 4);
        assert!(render_over(&g, &cam, &bad, &Options::default(), &mut d).is_err());
    }

    #[test]
    fn a_capture_behind_the_camera_draws_nothing() {
        let g = one_splat([0.0, 0.0, 10.0], 0.2, [1.0; 3], 1.0); // camera at +Z 2, looking -Z
        let mut d = buf(16, 16);
        let f = Frame::from_fov(16, 16, 45.0);
        let st = render_over(&g, &cam(2.0, 45.0), &f, &Options::default(), &mut d).expect("render");
        assert_eq!(st.drawn, 0);
        assert_eq!(d[0], [0.0; 4]);
    }

    #[test]
    fn the_frustum_cull_keeps_a_splat_that_reaches_into_the_frame() {
        // centred a long way off-axis, but with a radius that still covers the frame
        let g = one_splat([9.0, 0.0, 0.0], 12.0, [1.0, 1.0, 1.0], 1.0);
        let f = Frame::from_fov(64, 48, 45.0);
        let mut d = buf(64, 48);
        let st = render_over(&g, &cam(2.0, 45.0), &f, &Options::default(), &mut d).expect("render");
        assert_eq!(st.drawn, 1, "a splat whose extent reaches the frame is not culled");
        assert!(d.iter().any(|p| p[3] > 0.05), "and it paints");
    }

    #[test]
    fn the_frustum_cull_drops_a_splat_that_cannot_reach_the_frame() {
        let g = one_splat([9.0, 0.0, 0.0], 0.001, [1.0, 1.0, 1.0], 1.0);
        let f = Frame::from_fov(64, 48, 45.0);
        let mut d = buf(64, 48);
        let st = render_over(&g, &cam(2.0, 45.0), &f, &Options::default(), &mut d).expect("render");
        assert_eq!((st.projected, st.drawn), (0, 0), "{st:?}");
    }

    #[test]
    fn fit_distance_gives_a_positive_distance() {
        let g = one_splat([0.0; 3], 0.1, [1.0; 3], 1.0);
        assert!(fit_distance(&g, 45.0) > 0.0);
        assert!(fit_distance(&Gaussians::default(), 45.0) > 0.0);
    }
}
