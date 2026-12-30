//! `BuildVolume::object_state_templ` (`BuildVolume.cpp:302-380`): shared
//! 32-bit vertex classification, including bed-plane edge crossings.

use super::{Circle, ObjectState, SCENE_EPSILON};
use crate::geometry::CoordinateScale;
use crate::{Point3d, ProjectVolume, Transform3d};

#[derive(Clone, Copy)]
pub(super) struct ObjectStateOptions {
    pub(super) use_hull: bool,
    pub(super) may_be_below_bed: bool,
    pub(super) convex: bool,
}

pub(super) struct Circlef {
    center: [f32; 2],
    radius: f32,
}

impl Circlef {
    pub(super) fn new(circle: &Circle) -> Self {
        let factor = CoordinateScale::Normal.factor() as f32;
        Self {
            center: circle.center.map(|coordinate| coordinate as f32 * factor),
            radius: (circle.radius + SCENE_EPSILON) as f32 * factor,
        }
    }

    pub(super) fn contains(&self, max_z: f64, point: [f32; 3]) -> bool {
        let dx = point[0] - self.center[0];
        let dy = point[1] - self.center[1];
        let z_ok = max_z == f64::MAX || f64::from(point[2]) < max_z + SCENE_EPSILON;
        dx * dx + dy * dy <= self.radius * self.radius && z_ok
    }
}

/// `BuildVolume::object_state_templ` over a volume's mesh (or its cached convex hull when
/// `use_hull` is true and available), with `trafo * vertex` evaluated in `f32`.
pub(super) fn object_state(
    volume: &ProjectVolume,
    matrix: Transform3d,
    options: ObjectStateOptions,
    is_inside: impl Fn([f32; 3]) -> bool,
) -> ObjectState {
    let mesh = volume.mesh();
    let (vertices, triangles): (Vec<[f32; 3]>, &[[u32; 3]]) = if options.use_hull
        && let Some(hull) = mesh.convex_hull_3d()
    {
        (
            hull.vertices
                .iter()
                .map(|vertex| {
                    matrix.transform_point_f32(Point3d::new(
                        f64::from(vertex[0]),
                        f64::from(vertex[1]),
                        f64::from(vertex[2]),
                    ))
                })
                .collect(),
            &hull.facets,
        )
    } else {
        (
            mesh.vertices()
                .iter()
                .map(|vertex| matrix.transform_point_f32(*vertex))
                .collect(),
            mesh.triangles(),
        )
    };
    let world_min_z = -(SCENE_EPSILON as f32);
    if options.may_be_below_bed {
        let sign = |point: [f32; 3]| {
            if point[2] > world_min_z {
                1
            } else if point[2] < world_min_z {
                -1
            } else {
                0
            }
        };
        let mut sides = Vec::with_capacity(vertices.len());
        let mut num_above = 0;
        let mut num_inside = 0;
        let mut below_outside = false;
        for &point in &vertices {
            let side = sign(point);
            sides.push(side);
            if side >= 0 {
                num_above += 1;
                num_inside += usize::from(is_inside(point));
            } else if options.convex && !below_outside && !is_inside([point[0], point[1], 0.0]) {
                below_outside = true;
            }
        }
        if num_above == 0 {
            return ObjectState::Below;
        }
        let mut inside = num_inside > 0;
        let mut outside = num_inside < num_above;
        let test_crossings = num_above < vertices.len()
            && !(inside && outside)
            && (!(inside && !below_outside) || !options.convex);
        if test_crossings {
            let (crossed_inside, crossed_outside) =
                crossings(&vertices, triangles, &sides, world_min_z, &is_inside);
            inside |= crossed_inside;
            outside |= crossed_outside;
        }
        return classify(inside, outside);
    }
    let num_inside = vertices.iter().filter(|&&point| is_inside(point)).count();
    classify(num_inside > 0, num_inside < vertices.len())
}

fn classify(inside: bool, outside: bool) -> ObjectState {
    if !inside {
        return ObjectState::Outside;
    }
    if outside {
        ObjectState::Colliding
    } else {
        ObjectState::Inside
    }
}

fn crossings(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    sides: &[i8],
    world_min_z: f32,
    is_inside: &impl Fn([f32; 3]) -> bool,
) -> (bool, bool) {
    let mut inside = false;
    let mut outside = false;
    for triangle in triangles {
        let s = triangle.map(|index| sides[index as usize]);
        if s.iter().copied().min().unwrap_or(0) >= 0 || s.iter().copied().max().unwrap_or(0) <= 0 {
            continue;
        }
        for (previous, edge) in [(2, 0), (0, 1), (1, 2)] {
            if s[previous] * s[edge] != -1 {
                continue;
            }
            let p1 = vertices[triangle[previous] as usize];
            let p2 = vertices[triangle[edge] as usize];
            let t = (world_min_z - p1[2]) / (p2[2] - p1[2]);
            let point = [
                p1[0] + (p2[0] - p1[0]) * t,
                p1[1] + (p2[1] - p1[1]) * t,
                world_min_z,
            ];
            if is_inside(point) {
                inside = true;
            } else {
                outside = true;
            }
        }
        if inside && outside {
            break;
        }
    }
    (inside, outside)
}
