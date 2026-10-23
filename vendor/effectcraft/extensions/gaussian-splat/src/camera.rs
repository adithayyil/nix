//! The orbit camera: where the capture is seen from, and how a world point lands in camera space.
//!
//! Camera space is +X right, +Y **down**, +Z forward — the convention the 3DGS paper and every
//! COLMAP-derived viewer use, so a capture looks the way its author saw it.
//!
//! Captures disagree about which world axis is up: COLMAP (and therefore most 3DGS captures) is
//! +Y down, some exporters flip it, and modelling tools are +Z up. [`Up`] makes that choice
//! explicit instead of hiding it in a hard-coded rotation.

/// Which world axis points up in the capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Up {
    /// +Y points down: COLMAP, and so the captures `gaussian-splatting` and its forks produce.
    #[default]
    YDown,
    /// +Y points up.
    YUp,
    /// +Z points up (Blender, most modelling tools).
    ZUp,
}

impl Up {
    pub fn world_up(self) -> [f32; 3] {
        match self {
            Up::YDown => [0.0, -1.0, 0.0],
            Up::YUp => [0.0, 1.0, 0.0],
            Up::ZUp => [0.0, 0.0, 1.0],
        }
    }
}

/// An orbit camera around a target point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The point the camera orbits and looks at, in the capture's units.
    pub target: [f32; 3],
    /// Degrees around the up axis.
    pub yaw: f32,
    /// Degrees above/below the horizon (−90 looks straight down).
    pub pitch: f32,
    /// Degrees around the view direction.
    pub roll: f32,
    /// Distance from the target. `0` means "fit the capture" (see [`Camera::framed`]).
    pub distance: f32,
    /// Vertical field of view, degrees.
    pub fov_y: f32,
    /// Target offset in the camera's own right/up directions, in world units.
    pub pan: [f32; 2],
    pub up: Up,
}

impl Default for Camera {
    fn default() -> Self {
        Camera { target: [0.0; 3], yaw: 0.0, pitch: 0.0, roll: 0.0, distance: 0.0, fov_y: 45.0, pan: [0.0; 2], up: Up::YDown }
    }
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-12 && l.is_finite() { [v[0] / l, v[1] / l, v[2] / l] } else { [0.0, 0.0, 1.0] }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The rotation taking the canonical up `(0, 1, 0)` to `to` (shortest arc).
fn up_rotation(to: [f32; 3]) -> [[f32; 3]; 3] {
    let a = [0.0, 1.0, 0.0];
    let b = norm(to);
    let c = dot(a, b);
    if c < -0.999_999 {
        // 180°: any perpendicular axis works; X keeps it deterministic.
        return [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];
    }
    let v = cross(a, b);
    let k = 1.0 / (1.0 + c);
    [
        [1.0 - (v[1] * v[1] + v[2] * v[2]) * k, v[0] * v[1] * k - v[2], v[0] * v[2] * k + v[1]],
        [v[0] * v[1] * k + v[2], 1.0 - (v[0] * v[0] + v[2] * v[2]) * k, v[1] * v[2] * k - v[0]],
        [v[0] * v[2] * k - v[1], v[1] * v[2] * k + v[0], 1.0 - (v[0] * v[0] + v[1] * v[1]) * k],
    ]
}

fn apply(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// Rotation about `axis` by `deg` degrees (right-handed).
fn rotate(axis: [f32; 3], deg: f32) -> [[f32; 3]; 3] {
    let a = norm(axis);
    let (s, c) = deg.to_radians().sin_cos();
    let t = 1.0 - c;
    [
        [t * a[0] * a[0] + c, t * a[0] * a[1] - s * a[2], t * a[0] * a[2] + s * a[1]],
        [t * a[0] * a[1] + s * a[2], t * a[1] * a[1] + c, t * a[1] * a[2] - s * a[0]],
        [t * a[0] * a[2] - s * a[1], t * a[1] * a[2] + s * a[0], t * a[2] * a[2] + c],
    ]
}

#[cfg(test)]
fn mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

impl Camera {
    /// The camera's world-space basis `(right, up, forward)` and eye position, around its target.
    pub fn placement(&self) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
        let target = self.target;
        // Canonical frame: up = +Y, camera on a sphere at (yaw, pitch), looking at the origin.
        let yaw = self.yaw.to_radians();
        let pitch = self.pitch.clamp(-89.9, 89.9).to_radians();
        let dir = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let forward_c = norm([-dir[0], -dir[1], -dir[2]]);
        let right_c = norm(cross(forward_c, [0.0, 1.0, 0.0]));
        let up_c = norm(cross(right_c, forward_c));
        // Rotate the canonical frame so that its up lands on the capture's up.
        let anchor = up_rotation(self.up.world_up());
        let mut right = apply(anchor, right_c);
        let mut up = apply(anchor, up_c);
        let mut forward = apply(anchor, forward_c);
        if self.roll != 0.0 {
            let r = rotate(forward, self.roll);
            right = apply(r, right);
            up = apply(r, up);
            forward = apply(r, forward);
        }
        let eye_dir = apply(anchor, dir);
        let t = [
            target[0] + right[0] * self.pan[0] + up[0] * self.pan[1],
            target[1] + right[1] * self.pan[0] + up[1] * self.pan[1],
            target[2] + right[2] * self.pan[0] + up[2] * self.pan[1],
        ];
        let d = if self.distance > 0.0 { self.distance } else { 1.0 };
        let eye = [t[0] + eye_dir[0] * d, t[1] + eye_dir[1] * d, t[2] + eye_dir[2] * d];
        (right, up, forward, eye)
    }

    /// A copy framing a capture of this extent about `target`, at a distance that fits it.
    pub fn framed(mut self, target: [f32; 3], extent: f32) -> Camera {
        self.target = target;
        self.pan = [0.0; 2];
        let half = (self.fov_y.clamp(1.0, 179.0) * 0.5).to_radians();
        self.distance = if extent > 0.0 { extent * 0.5 / half.tan() * 0.75 } else { 1.0 };
        self
    }

    /// The rotation taking world space to camera space (a row-major 3×3).
    pub fn rotation(&self) -> [[f32; 3]; 3] {
        let (right, up, forward, _) = self.placement();
        // camera looks along +Z, +Y down: row 0 is right, row 1 is -up, row 2 is forward
        [right, [-up[0], -up[1], -up[2]], forward]
    }

    pub fn eye(&self) -> [f32; 3] {
        self.placement().3
    }

    /// World point → camera space (+X right, +Y down, +Z forward).
    pub fn to_camera(&self, p: [f32; 3]) -> [f32; 3] {
        let (right, up, forward, eye) = self.placement();
        let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
        [dot(right, d), -dot(up, d), dot(forward, d)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3], eps: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() <= eps)
    }

    #[test]
    fn yaw_zero_centres_the_target_at_the_camera_distance() {
        for up in [Up::YDown, Up::YUp, Up::ZUp] {
            let c = Camera { distance: 5.0, up, ..Camera::default() };
            let p = c.to_camera([0.0, 0.0, 0.0]);
            assert!(close(p, [0.0, 0.0, 5.0], 1e-4), "{up:?}: {p:?}");
        }
        // The up convention decides which side of the target the camera sits on, and that is
        // exactly why it is a parameter: with +Y up the camera is at +Z looking back (−Z),
        // with +Y down (COLMAP) it is at −Z looking along +Z.
        let up_cam = Camera { distance: 5.0, up: Up::YUp, ..Camera::default() };
        let down_cam = Camera { distance: 5.0, up: Up::YDown, ..Camera::default() };
        let ahead = [0.0, 0.0, 1.0];
        assert!(up_cam.to_camera(ahead)[2] < 5.0, "nearer along +Z when the camera is at +Z");
        assert!(down_cam.to_camera(ahead)[2] > 5.0, "farther along +Z when the camera is at -Z");
    }

    #[test]
    fn world_right_projects_to_camera_right() {
        let c = Camera { distance: 5.0, ..Camera::default() };
        let p = c.to_camera([1.0, 0.0, 0.0]);
        assert!(p[0] > 0.9, "{p:?}");
        assert!(p[1].abs() < 1e-4, "{p:?}");
    }

    #[test]
    fn y_down_up_axis_flips_the_image_vertically() {
        let down = Camera { distance: 5.0, up: Up::YDown, ..Camera::default() };
        let up = Camera { distance: 5.0, up: Up::YUp, ..Camera::default() };
        // A point above the target in world terms: -Y is "up" for a COLMAP capture.
        let p = [0.0, -1.0, 0.0];
        assert!(down.to_camera(p)[1] < 0.0, "-Y is up, so it maps to negative camera y");
        assert!(up.to_camera(p)[1] > 0.0, "+Y up means -Y is below: positive camera y");
    }

    #[test]
    fn pitch_and_roll_stay_orthonormal() {
        for (yaw, pitch, roll) in [(0.0, 0.0, 0.0), (37.0, 21.0, 12.0), (-120.0, -60.0, 44.0)] {
            let c = Camera { yaw, pitch, roll, distance: 3.0, ..Camera::default() };
            let (r, u, f, _) = c.placement();
            assert!((dot(r, r) - 1.0).abs() < 1e-4);
            assert!((dot(u, u) - 1.0).abs() < 1e-4);
            assert!((dot(f, f) - 1.0).abs() < 1e-4);
            assert!(dot(r, u).abs() < 1e-4 && dot(r, f).abs() < 1e-4 && dot(u, f).abs() < 1e-4);
        }
    }

    #[test]
    fn up_rotation_maps_canonical_up_onto_each_axis() {
        for up in [Up::YDown, Up::YUp, Up::ZUp] {
            let m = up_rotation(up.world_up());
            let got = apply(m, [0.0, 1.0, 0.0]);
            assert!(close(got, up.world_up(), 1e-4), "{up:?}: {got:?}");
        }
    }

    #[test]
    fn framing_fits_the_extent_in_the_vertical_field_of_view() {
        let c = Camera { fov_y: 40.0, ..Camera::default() }.framed([0.0; 3], 2.0);
        let half_h = c.distance * (20.0f32).to_radians().tan();
        assert!(half_h > 0.7 && half_h < 1.0, "half height {half_h} for a 2-unit capture");
    }

    #[test]
    fn mul_is_associative_for_these_rotations() {
        let a = rotate([0.0, 1.0, 0.0], 30.0);
        let b = rotate([1.0, 0.0, 0.0], 45.0);
        let c = rotate([0.0, 0.0, 1.0], 60.0);
        let m1 = mul(mul(a, b), c);
        let m2 = mul(a, mul(b, c));
        for i in 0..3 {
            assert!(close(m1[i], m2[i], 1e-4), "{m1:?} vs {m2:?}");
        }
    }
}
