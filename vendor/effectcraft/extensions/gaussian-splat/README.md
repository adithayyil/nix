# Gaussian Splat — a 3D Gaussian splatting extension for EffectCraft

Renders a captured scene (a 3D Gaussian splatting capture: `.ply` from the reference
`gaussian-splatting` training code, or the compact `.splat`) into a layer, so a photoreal 3D
capture composites like any other footage: masks, blend modes, track mattes, effects, colour
management and the layer's own transform all apply on top of it.

It is a Rust effect plug-in (`org.effectcraft.gaussian-splat`, category **3D Channel**), registered
by `effectcraft_host::session()`, so the app, `effectcraft-cli` and the MCP server all list it.

## Why the maths is what it is

Read before writing:

* **Kerbl, Kopanas, Leimkühler, Drettakis — _3D Gaussian Splatting for Real-Time Radiance Field
  Rendering_, SIGGRAPH 2023** (arXiv:2308.04079). Primitives are anisotropic 3D Gaussians; the
  renderer projects each to a 2D ellipse with the Jacobian of the perspective divide and
  alpha-composites them in depth order. The reference implementation also adds a screen-space
  dilation of `0.3` to the 2D covariance — a training crutch that is *wrong for a compositor*,
  see below.
* **Zwicker, Pfister, van Baar, Gross — _EWA Splatting_, 2001**. The projection is a local affine
  approximation of perspective (exact only at the splat's centre) plus a low-pass filter for
  resampling; the EWA filter is the ancestor of the covariance projection 3DGS uses.
* **Yu, Chen, Huang, Sattler, Geiger — _Mip-Splatting: Alias-free 3D Gaussian Splatting_, CVPR 2024**
  (arXiv:2311.16493). Two fixes that matter here, because an effect renders at *many* sampling
  rates — full resolution, half-resolution previews, region-of-interest renders, zoomed viewers:
  1. a **2D Mip filter**, `Σ₂D += s·I` with the amplitude correction `√(det Σ₂D / det(Σ₂D + s·I))`
     (eq. 10), replacing 3DGS's dilation constant. Without it a splat smaller than a pixel keeps
     its full peak alpha and a zoomed-out capture glows and crawls;
  2. an optional **3D smoothing filter** on the covariance (eq. 9), for detail finer than the
     deliverable's pixel grid.
* **Huang et al. — _2D Gaussian Splatting_, 2024**, for the surface-alignment reading of what the
  scale/rotation pair means; not implemented here (surfels would need a different opacity model).

Implemented, in `src/render.rs`: EWA projection (`Σ₂D = J W Σ Wᵀ Jᵀ`), the Mip filter with its
amplitude term, the 3D smoothing term, front-to-back alpha compositing
`C = Σ cᵢ αᵢ ∏_{j<i}(1−αⱼ)` with a 1/1024 transmittance early-out, and an energy-preserving
screen-space budget.

Not implemented, deliberately: higher-order spherical harmonics (view-dependent colour). The
`f_rest_*` coefficients are skipped at parse time, so a 1M-splat capture costs 56 bytes a splat
instead of 248 — a composited element sits at a fixed camera path, and the DC term is what a
diffuse-looking surface needs. A fill light or a colour correction does the rest. Say so in the
brief if a shot needs specular view dependence.

## Using it

1. Apply **Effect ▸ 3D Channel ▸ Gaussian Splat** to a layer (a solid works as the container).
2. Choose the capture in Effect Controls (**Capture**). The first frame parses it; after that it
   is cached until the file changes.
3. Orbit: `Orbit Y`, `Orbit X`, `Roll`, `Distance` (`0` auto-frames the capture), `Field of View`,
   `Pan X/Y`, `World Up`.
4. Grade: `Exposure`, `Opacity`, `Splat Size`, `Anti-alias (Mip filter)`, `Anti-alias Width`,
   `3D Smoothing`, `Splat Budget`, `Blend With Layer` (Over / Behind / Add / Replace).

Everything is a normal property: animate it, put an expression on it, drive it from a script or an
agent (`prop.set {"path": "effects/#1/yaw", "value": 30}`).

`World Up` exists because captures disagree about which axis is up: COLMAP reconstructions (and so
most 3DGS captures) are **+Y down**, some exporters flip it, and modelling tools are **+Z up**.
Getting this wrong is the difference between an orbit and a barrel roll, so it is a parameter, not
a hard-coded rotation.

## Turn an image into 3D

The **Capture** parameter also takes images (`.png` `.jpg` `.jpeg` `.webp`). Tick **Turn to 3D**
and the layer renders the single-view reconstruction: the Splatter Image predictor (arXiv:2312.13134)
— reconstruction as image-to-image translation, one U-Net pass emitting one Gaussian per pixel —
run in-process through pure-Rust `tract-onnx`, no python, no network. Tick **Export .ply next to
image** to also write the raw-activation reference-3DGS ply beside the source image (what the
loader, Blender and the INRIA tooling read back).

* The ONNX file is not bundled: put the authors' Objaverse-LVIS predictor exported once to ONNX
  (with the source camera baked in) at `<data>/effectcraft/models/splatter_image_lvis.onnx`
  (`$XDG_DATA_HOME`, default `~/.local/share`). The export recipe lives in `image2splat/export_onnx.py`.
* No segmentation model: the foreground is the border-connected part of the image that is not
  within 32 RGB of the border's own colour clusters (up to four — two-tone backgrounds happen),
  or the alpha channel when the image already has real transparency. Photos on plain backgrounds
  need nothing; cluttered scenes refuse with a message rather than reconstructing junk.
* A reconstructed capture is rotated into the renderer's canonical orbit frame, so the front view
  (the input camera's) is what the effect's defaults show; orbit away for the other sides.
* Reconstructed captures are cached by path, mtime and size like parsed ones.
* **Speed**: the tract EinSum declutter pass has a bug on the exported graph (a size-1 trailing
  axis substitution), so the model runs typed-but-undecluttered: ~7.4 s a 128² forward pass in
  release on the developer's machine, first frame after picking an image, then cached. With
  decluttering fixed upstream this should drop several-fold.
* **Back views are the model's guess**, not observations: the U-Net sees one photo, so orbiting
  away shows the plausible completion it emitted — watch it before you sell it as the object's
  other side.

## Performance (measured, not claimed)

`cargo run --release -p effectcraft-gaussian-splat --example bench_splat -- <splats> <w> <h>`
on a Ryzen 7 PRO 5850U (8 cores / 16 threads, integrated GPU):

| capture | output | drawn | frame time |
|---|---|---|---|
| 200k splats | 1920×1080 | 197k | **154 ms** |
| 1M splats | 1920×1080 | 400k (budget) | **238 ms** |
| 1M splats | 960×540 | 400k (budget) | **167 ms** |

The synthetic scene is the worst case (a fuzzy ball: every splat on screen and overlapping). The
budget is the lever: `Splat Budget` drops the least visible splats per frame by projected
importance (`α·r²`), and `Stats` reports what it dropped. Useful defaults: 400k for interactivity,
up to 4M for a final render.

A CPU effect cannot be as fast as the CUDA rasterizer on a GPU — the point here is that a splat
element can be *composited* without leaving the app, at preview quality, and delivered at any
resolution. A GPU path would be a `gpu: true` EffectSpec alongside this one.

## What is verified, and how

`cargo test -p effectcraft-gaussian-splat` (29 tests) and
`cargo test -p effectcraft-host --test gaussian_splat` (3 integration tests in a full session):

* **parsers**: reference-layout ascii and binary `.ply`, `.splat`, a mesh ply with a `face`
  element skipped, activations (sigmoid/exp/normalise, `0.5 + C₀·f_dc`), non-finite splats dropped,
  and eight malformed inputs (truncated, no `end_header`, no `x/y/z`, absurd vertex counts, odd
  `.splat` length, missing file) all returning an error rather than panicking;
* **camera**: target centring at the camera distance for all three up conventions, orthonormal
  basis under yaw/pitch/roll, the up-axis rotation, auto-framing;
* **projection**: a splat on the axis lands on the principal point, one at +X lands right of it,
  premultiplied output never exceeds alpha, a capture behind the camera draws nothing;
* **compositing**: the near splat wins over the far one, `Over`/`Behind`/`Add` against existing
  pixels, determinism across two renders;
* **filters**: the Mip filter *dims* a sub-pixel splat (the 3DGS dilation constant brightens it) —
  the anti-glow property, measured as total alpha across the frame;
* **budget & culling**: the budget keeps the most visible splats and reports it; the conservative
  frustum pre-cull drops a splat that cannot reach the frame and never drops one that reaches it;
* **integration**: the effect is listed with a `file` parameter, a capture renders into a layer
  (both splats at their projected positions, colours in the right channels), the orbit moves them,
  and a broken capture leaves the frame unchanged.

A visual check exists so this is not only assertions: `--example render_demo` writes a PPM of a
60k-splat torus with three floating splats (self-occlusion, curvature, and depth ordering in one
image).

## Limits

* **DC colour only** — no view-dependent highlights (above).
* **Reconstruction quality is the model's** (arXiv:2312.13134), not this pipeline's: the serving,
  preprocessing, ply writer and renderer are ours, the weights are the authors'.
* **Per-frame global depth sort**, not a per-tile sort: the standard approximation for
  point-splat compositing. It is exact for the sorted-uniform case and can mis-order splats that
  interpenetrate; captures are surfaces, so this shows up rarely.
* **No temporal accumulation or reprojection**: each frame is rendered from scratch, so animation
  is deterministic rather than cheap. Motion blur is the comp's, applied to the finished layer.
* **Its own camera, not the comp's 3D camera.** A capture's units are its own (COLMAP is
  arbitrary, often metres); a comp camera's position is in comp pixels. Wiring a capture into a
  comp's 3D scene is a bigger feature (an Advanced 3D layer type), not an effect.
* **Memory**: three captures are cached, ~56 bytes a splat, so three 1M captures is ~170 MB.
* **Compositing happens in the buffer's numbers**, like every EffectCraft effect: the splats blend
  with the values the layer already holds. In an 8/16 bpc comp those are display-encoded, so two
  bright, very different colours overlapping show the usual gamma-space seam. For a physically
  correct blend use a 32 bpc comp with a linearized working space — the effect needs no setting
  then, because the buffer already is linear.
