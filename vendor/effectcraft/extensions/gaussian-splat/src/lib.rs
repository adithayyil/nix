//! 3D Gaussian splatting for EffectCraft: a Rust effect plug-in that renders a captured scene
//! (an INRIA-style `.ply`, or a `.splat`) into a layer, so a photoreal 3D capture can be
//! composited, masked, colour-graded and animated like any other layer.
//!
//! # What it does
//!
//! Each primitive is an anisotropic 3D Gaussian: a centre, a rotation, three scales, an opacity
//! and a colour. Rendering projects each one to a 2D ellipse and alpha-composites them front to
//! back. The maths is the one in the 3DGS and EWA papers, with the Mip-Splatting filters, because
//! a compositor renders at *many* sampling rates (preview resolutions, zoom, motion blur) and the
//! naive dilation term brightens and aliases as soon as the rate changes:
//!
//! * projection: `Σ₂D = J W Σ Wᵀ Jᵀ` with `J` the Jacobian of the perspective divide at the
//!   Gaussian's centre (Zwicker et al. 2001; Kerbl et al. 2023, eq. 2–4);
//! * anti-aliasing: `Σ₂D += s·I` with the amplitude correction `√(det Σ₂D / det(Σ₂D + s·I))`,
//!   the 2D Mip filter (Yu et al., CVPR 2024, eq. 10). Not the 3DGS dilation constant `0.3`,
//!   which is a training-time crutch that dilates and brightens when the image is resampled;
//! * 3D smoothing (Yu et al., eq. 9): an optional isotropic blur on the 3D covariance for
//!   captures whose detail is finer than the deliverable's pixel grid;
//! * compositing: `C = Σ cᵢ αᵢ ∏_{j<i}(1−αⱼ)` front to back with early-out at 1/1024
//!   transmittance, in premultiplied linear RGBA.
//!
//! # Layout
//!
//! | module | |
//! |---|---|
//! | [`loader`] | `.ply` (ascii and binary little-endian) and `.splat` parsing into [`Gaussians`] |
//! | [`camera`] | orbit camera: yaw, pitch, roll, distance, field of view, world-up convention |
//! | [`render`] | projection, budget, depth sort, striped parallel raster, blend modes |
//! | `plugin` | the EffectCraft effect (`org.effectcraft.gaussian-splat`) |
//!
//! Every module is usable on its own: [`load`] + [`render::render`] renders into any premultiplied
//! RGBA `f32` buffer, with no EffectCraft types involved, which is what the tests do.

pub mod camera;
pub mod loader;
pub mod plugin;
pub mod predict;
pub mod render;

pub use camera::{Camera, Up};
pub use loader::{Gaussians, load};
pub use render::{Blend, Frame, Options, Stats, render_over};

/// Register the plug-in with EffectCraft's effect registry (idempotent: a second call is a no-op).
///
/// Call it once at start-up, next to the other session setup:
///
/// ```no_run
/// # fn main() {
/// effectcraft_gaussian_splat::register().ok();
/// # }
/// ```
pub fn register() -> Result<(), String> {
    plugin::register()
}
