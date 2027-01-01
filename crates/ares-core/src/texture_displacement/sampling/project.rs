use super::super::{TextureBlendMode, TextureDisplacementLayer};

pub type Vec2f = [f32; 2];
pub type Vec3f = [f32; 3];

#[inline]
fn sub(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn add(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn scale(a: Vec3f, s: f32) -> Vec3f {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub(super) fn dot(a: Vec3f, b: Vec3f) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline]
fn cross(a: Vec3f, b: Vec3f) -> Vec3f {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn norm(a: Vec3f) -> f32 {
    (a[0] * a[0] + (a[1] * a[1] + a[2] * a[2])).sqrt()
}

#[inline]
fn normalize(a: Vec3f) -> Vec3f {
    let l = norm(a);
    if l > 0.0 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UvTransform {
    pub scale: f32,
    pub cs: f32,
    pub sn: f32,
    pub aspect: f32,
    pub offset: Vec2f,
}

impl UvTransform {
    pub fn new(layer: &TextureDisplacementLayer, aspect: f32, normalized_uv: bool) -> Self {
        let scale = if normalized_uv || layer.tiling_scale <= 1e-6 {
            1.0
        } else {
            1.0 / layer.tiling_scale
        };
        let rad = layer.rotation_deg * (std::f64::consts::PI as f32) / 180.0;
        Self {
            scale,
            cs: rad.cos(),
            sn: rad.sin(),
            aspect: if normalized_uv { 1.0 } else { aspect },
            offset: layer.offset,
        }
    }

    pub fn apply(&self, planar: Vec2f) -> Vec2f {
        let scaled = [planar[0] * self.scale, planar[1] * self.scale];
        let mut rotated = [
            scaled[0] * self.cs - scaled[1] * self.sn,
            scaled[0] * self.sn + scaled[1] * self.cs,
        ];
        if self.aspect > 0.0 && self.aspect != 1.0 {
            rotated[1] *= self.aspect;
        }
        [rotated[0] + self.offset[0], rotated[1] + self.offset[1]]
    }
}

pub fn apply_uv_transform(
    planar: Vec2f,
    layer: &TextureDisplacementLayer,
    aspect: f32,
    normalized_uv: bool,
) -> Vec2f {
    let scale = if normalized_uv || layer.tiling_scale <= 1e-6 {
        1.0
    } else {
        1.0 / layer.tiling_scale
    };
    let scaled = [planar[0] * scale, planar[1] * scale];
    let rad = layer.rotation_deg * (std::f64::consts::PI as f32) / 180.0;
    let cs = rad.cos();
    let sn = rad.sin();
    let mut rotated = [
        scaled[0] * cs - scaled[1] * sn,
        scaled[0] * sn + scaled[1] * cs,
    ];
    if !normalized_uv && aspect > 0.0 && aspect != 1.0 {
        rotated[1] *= aspect;
    }
    [rotated[0] + layer.offset[0], rotated[1] + layer.offset[1]]
}

pub fn blend_displacement(accumulated: f32, value: f32, mode: TextureBlendMode) -> f32 {
    match mode {
        TextureBlendMode::Subtract => accumulated - value,
        TextureBlendMode::Multiply => accumulated * value,
        TextureBlendMode::Divide => {
            const MIN_DIVISOR: f32 = 0.05;
            let divisor = if value.abs() < MIN_DIVISOR {
                MIN_DIVISOR.copysign(if value < 0.0 { -1.0 } else { 1.0 })
            } else {
                value
            };
            accumulated / divisor
        }
        TextureBlendMode::Override => value,
        TextureBlendMode::Add => accumulated + value,
    }
}

pub fn project_uv_projective(m: &[f32; 12], position: Vec3f) -> Option<Vec2f> {
    let (x, y, z) = (position[0], position[1], position[2]);
    let w = m[8] * x + m[9] * y + m[10] * z + m[11];
    if w.is_nan() || w <= 1e-6 {
        return None;
    }
    Some([
        (m[0] * x + m[1] * y + m[2] * z + m[3]) / w,
        (m[4] * x + m[5] * y + m[6] * z + m[7]) / w,
    ])
}

#[inline]
fn box_face_sign(n: f32) -> f32 {
    if n >= 0.0 { 1.0 } else { -1.0 }
}

#[inline]
pub(super) fn box_plane_yz(p: Vec3f, nx: f32) -> Vec2f {
    [box_face_sign(nx) * p[1], -p[2]]
}

#[inline]
pub(super) fn box_plane_xz(p: Vec3f, ny: f32) -> Vec2f {
    [-box_face_sign(ny) * p[0], -p[2]]
}

#[inline]
pub(super) fn box_plane_xy(p: Vec3f, nz: f32) -> Vec2f {
    [box_face_sign(nz) * p[0], -p[1]]
}

pub fn box_projection_axes(normal: Vec3f) -> (Vec3f, Vec3f) {
    let n = [normal[0].abs(), normal[1].abs(), normal[2].abs()];
    if n[0] >= n[1] && n[0] >= n[2] {
        let s = box_face_sign(normal[0]);
        ([s * 0.0, s * 1.0, s * 0.0], [-0.0, -0.0, -1.0])
    } else if n[1] >= n[0] && n[1] >= n[2] {
        let s = -box_face_sign(normal[1]);
        ([s * 1.0, s * 0.0, s * 0.0], [-0.0, -0.0, -1.0])
    } else {
        let s = box_face_sign(normal[2]);
        ([s * 1.0, s * 0.0, s * 0.0], [-0.0, -1.0, -0.0])
    }
}

pub fn project_planar(position: Vec3f, normal: Vec3f) -> Vec2f {
    let n = [normal[0].abs(), normal[1].abs(), normal[2].abs()];
    if n[0] >= n[1] && n[0] >= n[2] {
        return box_plane_yz(position, normal[0]);
    }
    if n[1] >= n[0] && n[1] >= n[2] {
        return box_plane_xz(position, normal[1]);
    }
    box_plane_xy(position, normal[2])
}

pub fn project_cylindrical(position: Vec3f, patch_center: Vec3f, patch_axis: Vec3f) -> Vec2f {
    let up = if norm(patch_axis) > 1e-8 {
        normalize(patch_axis)
    } else {
        [0.0, 0.0, 1.0]
    };
    let arbitrary = if dot(up, [0.0, 0.0, 1.0]).abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = normalize(cross(up, arbitrary));
    let fwd = normalize(cross(up, right));
    let rel = sub(position, patch_center);
    let along_axis = dot(rel, up);
    let x = dot(rel, right);
    let y = dot(rel, fwd);
    let radius = (x * x + y * y).sqrt();
    let angle = y.atan2(x);
    [angle * radius, -along_axis]
}

pub fn project_spherical(position: Vec3f, patch_center: Vec3f) -> Vec2f {
    let rel = sub(position, patch_center);
    let radius = norm(rel);
    if radius < 1e-8 {
        return [0.0, 0.0];
    }
    let dir = [rel[0] / radius, rel[1] / radius, rel[2] / radius];
    let longitude = dir[1].atan2(dir[0]);
    let latitude = dir[2].clamp(-1.0, 1.0).asin();
    [longitude * radius, -latitude * radius]
}

pub fn triplanar_weights(normal: Vec3f) -> Vec3f {
    let mut w = [normal[0].abs(), normal[1].abs(), normal[2].abs()];
    w = [w[0] * w[0], w[1] * w[1], w[2] * w[2]];
    [w[0] * w[0], w[1] * w[1], w[2] * w[2]]
}
