use crate::Transform3d;
use std::sync::Arc;

pub const EPSILON: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3(pub [f64; 3]);

impl Vec3 {
    pub const ZERO: Self = Self([0.0, 0.0, 0.0]);
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self([x, y, z])
    }
    pub fn x(self) -> f64 {
        self.0[0]
    }
    pub fn y(self) -> f64 {
        self.0[1]
    }
    pub fn z(self) -> f64 {
        self.0[2]
    }
    pub fn plus(self, o: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
    pub fn minus(self, o: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] - o.0[i]))
    }
    pub fn scale(self, s: f64) -> Self {
        Self(self.0.map(|v| v * s))
    }
    pub fn div_by(self, s: f64) -> Self {
        Self(self.0.map(|v| v / s))
    }
    pub fn dot(self, o: Self) -> f64 {
        (self.0[0] * o.0[0] + self.0[1] * o.0[1]) + self.0[2] * o.0[2]
    }
    pub fn cross(self, o: Self) -> Self {
        Self([
            self.0[1] * o.0[2] - self.0[2] * o.0[1],
            self.0[2] * o.0[0] - self.0[0] * o.0[2],
            self.0[0] * o.0[1] - self.0[1] * o.0[0],
        ])
    }
    pub fn squared_norm(self) -> f64 {
        self.dot(self)
    }
    pub fn norm(self) -> f64 {
        self.squared_norm().sqrt()
    }
    pub fn normalized(self) -> Self {
        let z = self.squared_norm();
        if z > 0.0 { self.div_by(z.sqrt()) } else { self }
    }
    pub fn abs(self) -> Self {
        Self(self.0.map(f64::abs))
    }
    pub fn is_approx(self, o: Self) -> bool {
        let diff = self.minus(o);
        let prec = 1e-12;
        diff.squared_norm() <= prec * prec * self.squared_norm().min(o.squared_norm())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceFeatureType {
    Undef = 0,
    Point = 1,
    Edge = 2,
    Circle = 4,
    Plane = 8,
}

impl SurfaceFeatureType {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

#[derive(Clone, Debug)]
pub struct SurfaceFeature {
    pub kind: SurfaceFeatureType,
    pub pt1: Vec3,
    pub pt2: Vec3,
    pub pt3: Option<Vec3>,
    pub value: f64,
    pub world_tran: Transform3d,
    pub world_plane_features: Option<Arc<Vec<SurfaceFeature>>>,
}

impl SurfaceFeature {
    pub fn new(
        kind: SurfaceFeatureType,
        pt1: Vec3,
        pt2: Vec3,
        pt3: Option<Vec3>,
        value: f64,
    ) -> Self {
        Self {
            kind,
            pt1,
            pt2,
            pt3,
            value,
            world_tran: Transform3d::IDENTITY,
            world_plane_features: None,
        }
    }
    pub fn point(p: Vec3) -> Self {
        Self::new(SurfaceFeatureType::Point, p, Vec3::ZERO, None, 0.0)
    }
    pub fn edge(a: Vec3, b: Vec3, extra: Option<Vec3>) -> Self {
        Self::new(SurfaceFeatureType::Edge, a, b, extra, 0.0)
    }
    pub fn circle(center: Vec3, normal: Vec3, radius: f64) -> Self {
        Self::new(SurfaceFeatureType::Circle, center, normal, None, radius)
    }
    pub fn plane(normal: Vec3, origin: Vec3, index: usize) -> Self {
        Self::new(
            SurfaceFeatureType::Plane,
            normal,
            origin,
            None,
            index as f64 + 0.0001,
        )
    }
    pub fn get_type(&self) -> SurfaceFeatureType {
        self.kind
    }
    pub fn get_point(&self) -> Vec3 {
        self.pt1
    }
    pub fn get_edge(&self) -> (Vec3, Vec3) {
        (self.pt1, self.pt2)
    }
    pub fn get_circle(&self) -> (Vec3, f64, Vec3) {
        (self.pt1, self.value, self.pt2)
    }
    pub fn get_plane(&self) -> (i32, Vec3, Vec3) {
        (self.value as i32, self.pt1, self.pt2)
    }
    pub fn get_extra_point(&self) -> Option<Vec3> {
        self.pt3
    }
    pub fn get_value(&self) -> f64 {
        self.value
    }
    pub fn translate_transform(&mut self, tran: Transform3d) {
        match self.kind {
            SurfaceFeatureType::Point => self.pt1 = transform_point(tran, self.pt1),
            SurfaceFeatureType::Edge => {
                self.pt1 = transform_point(tran, self.pt1);
                self.pt2 = transform_point(tran, self.pt2);
                if let Some(extra) = self.pt3 {
                    self.pt3 = Some(transform_point(tran, extra));
                }
            }
            SurfaceFeatureType::Plane => {
                let m = tran.to_column_major();
                let linear = [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]];
                let inv = super::ops::inverse3(linear);
                let inv_t = [
                    [inv[0][0], inv[1][0], inv[2][0]],
                    [inv[0][1], inv[1][1], inv[2][1]],
                    [inv[0][2], inv[1][2], inv[2][2]],
                ];
                self.pt1 = super::ops::mat3_vec(inv_t, self.pt1).normalized();
                self.pt2 = transform_point(tran, self.pt2);
            }
            SurfaceFeatureType::Circle => {
                let local_normal = self.pt2;
                let local_center = self.pt1;
                let temp_pt2 = transform_point(tran, local_normal.plus(local_center));
                self.pt1 = transform_point(tran, self.pt1);
                let world_center = self.pt1;
                self.pt2 = temp_pt2.minus(self.pt1).normalized();
                let mut value = self.value;
                let new_pt = get_one_point_in_plane(local_center, local_normal);
                let mut intersection = Vec3::ZERO;
                get_point_projection_to_plane(
                    new_pt,
                    local_center,
                    local_normal,
                    &mut intersection,
                );
                let local_radius_pt = intersection
                    .minus(local_center)
                    .normalized()
                    .scale(value)
                    .plus(local_center);
                let radius_pt = transform_point(tran, local_radius_pt);
                value = radius_pt.minus(world_center).norm();
                self.value = value;
            }
            SurfaceFeatureType::Undef => {}
        }
    }
}

pub fn transform_point(tran: Transform3d, point: Vec3) -> Vec3 {
    let m = tran.to_column_major();
    let linear =
        |row: usize| m[row] * point.0[0] + (m[4 + row] * point.0[1] + m[8 + row] * point.0[2]);
    Vec3::new(linear(0) + m[12], linear(1) + m[13], linear(2) + m[14])
}

pub fn get_point_projection_to_plane(
    pt: Vec3,
    plane_origin: Vec3,
    plane_normal: Vec3,
    out: &mut Vec3,
) -> bool {
    let normal = plane_normal.normalized();
    let ba = plane_origin.minus(pt);
    let length = ba.dot(normal);
    *out = pt.plus(normal.scale(length));
    true
}

pub fn get_one_point_in_plane(plane_origin: Vec3, plane_normal: Vec3) -> Vec3 {
    let mut dir = Vec3::new(1.0, 0.0, 0.0);
    let eps = 1e-3_f32;
    if (plane_normal.dot(dir).abs() as f32) > 1.0_f32 - eps {
        dir = Vec3::new(0.0, 1.0, 0.0);
    }
    let new_pt = plane_origin.plus(dir);
    let mut result = Vec3::ZERO;
    get_point_projection_to_plane(new_pt, plane_origin, plane_normal, &mut result);
    result
}

#[derive(Clone, Copy, Debug)]
pub struct DistAndPoints {
    pub dist: f64,
    pub from: Vec3,
    pub to: Vec3,
}

impl DistAndPoints {
    pub fn new(dist: f64, from: Vec3, to: Vec3) -> Self {
        Self { dist, from, to }
    }
    pub fn swap_endpoints(&mut self) {
        std::mem::swap(&mut self.from, &mut self.to);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AngleAndEdges {
    pub angle: f64,
    pub center: Vec3,
    pub e1: (Vec3, Vec3),
    pub e2: (Vec3, Vec3),
    pub radius: f64,
    pub coplanar: bool,
}

impl AngleAndEdges {
    pub const DUMMY: Self = Self {
        angle: 0.0,
        center: Vec3::ZERO,
        e1: (Vec3::ZERO, Vec3::ZERO),
        e2: (Vec3::ZERO, Vec3::ZERO),
        radius: 0.0,
        coplanar: true,
    };
}

#[derive(Clone, Debug, Default)]
pub struct MeasurementResult {
    pub angle: Option<AngleAndEdges>,
    pub distance_infinite: Option<DistAndPoints>,
    pub distance_strict: Option<DistAndPoints>,
    pub distance_xyz: Option<Vec3>,
}

impl MeasurementResult {}

#[derive(Clone, Copy, Debug)]
pub struct AssemblyAction {
    pub can_set_to_parallel: bool,
    pub can_set_to_center_coincidence: bool,
    pub can_set_feature_1_reverse_rotation: bool,
    pub can_set_feature_2_reverse_rotation: bool,
    pub can_around_center_of_faces: bool,
    pub has_parallel_distance: bool,
    pub parallel_distance: f32,
    pub angle_radian: f32,
    pub tran_for_parallel: Transform3d,
    pub tran_for_center_coincidence: Transform3d,
    pub tran_for_reverse_rotation: Transform3d,
}

impl Default for AssemblyAction {
    fn default() -> Self {
        Self {
            can_set_to_parallel: false,
            can_set_to_center_coincidence: false,
            can_set_feature_1_reverse_rotation: false,
            can_set_feature_2_reverse_rotation: false,
            can_around_center_of_faces: false,
            has_parallel_distance: false,
            parallel_distance: 0.0,
            angle_radian: 0.0,
            tran_for_parallel: Transform3d::IDENTITY,
            tran_for_center_coincidence: Transform3d::IDENTITY,
            tran_for_reverse_rotation: Transform3d::IDENTITY,
        }
    }
}

pub fn edge_direction(from: Vec3, to: Vec3) -> Vec3 {
    to.minus(from).normalized()
}
pub fn edge_direction_pair(e: (Vec3, Vec3)) -> Vec3 {
    edge_direction(e.0, e.1)
}
pub fn plane_normal(plane: &SurfaceFeature) -> Vec3 {
    plane.get_plane().1
}
pub fn are_parallel_vec(v1: Vec3, v2: Vec3) -> bool {
    (v1.dot(v2).abs() - 1.0).abs() < EPSILON
}
pub fn are_perpendicular_vec(v1: Vec3, v2: Vec3) -> bool {
    v1.dot(v2).abs() < EPSILON
}
pub fn are_parallel_edges(e1: (Vec3, Vec3), e2: (Vec3, Vec3)) -> bool {
    are_parallel_vec(e1.1.minus(e1.0), e2.1.minus(e2.0))
}

impl PartialEq for SurfaceFeature {
    fn eq(&self, other: &Self) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match self.kind {
            SurfaceFeatureType::Undef => false,
            SurfaceFeatureType::Point => self.pt1.is_approx(other.pt1),
            SurfaceFeatureType::Edge => {
                (self.pt1.is_approx(other.pt1) && self.pt2.is_approx(other.pt2))
                    || (self.pt1.is_approx(other.pt2) && self.pt2.is_approx(other.pt1))
            }
            SurfaceFeatureType::Plane | SurfaceFeatureType::Circle => {
                self.pt1.is_approx(other.pt1)
                    && self.pt2.is_approx(other.pt2)
                    && (self.value - other.value).abs() < EPSILON
            }
        }
    }
}
