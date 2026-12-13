use super::{CutGroove, CutMesh, Point3d, Transform3d};
use crate::geometry::ray_triangle::{Vec3, dot3, intersect_triangle, sub3};

pub(super) fn lines_hit(
    mesh: &CutMesh,
    source: Transform3d,
    frame: Transform3d,
    radius: f32,
    groove: CutGroove,
) -> bool {
    let Some(inverse) = source.try_inverse_affine() else {
        return false;
    };
    let local_frame = inverse.then(frame);
    // GLGizmoCut.cpp:817–873 forms the endpoints in float, not in world doubles.
    let depth = groove.depth as f32;
    let width = groove.width as f32;
    let flap = groove.flap_angle_radians();
    let neck = 0.5 * width;
    let mouth = 0.5 * (width + 2.0 * (depth / flap.sin()) * flap.cos());
    let y = 0.5 * (1.5 * (1.5 * radius));
    let taper = y * groove.groove_angle_radians().tan();
    let z = 0.5 * depth;
    let groove_width = super::calculate_groove_width(groove, radius);
    let gap = groove.gap as f32;
    let point = |x: f32, y: f32, z: f32| {
        let p = local_frame.transform_point(Point3d::new(x.into(), y.into(), z.into()));
        [p.x, p.y, p.z]
    };
    let eps = triangle_epsilon(mesh);
    (0..groove.count).all(|index| {
        let factor = -0.5 * (groove.count - 1) as f32 + index as f32;
        let offset = factor * (gap + groove_width);
        [-1.0, 1.0].into_iter().all(|side| {
            [
                (mouth + taper, neck - taper, z),
                (neck + taper, mouth + taper, -z),
            ]
            .into_iter()
            .all(|(x0, x1, h)| {
                line_hits(
                    mesh,
                    point(side * x0 + offset, -y, h),
                    point(side * x1 + offset, y, h),
                    eps,
                )
            })
        })
    })
}

fn triangle_epsilon(mesh: &CutMesh) -> f64 {
    // AABBTreeIndirect.hpp scales the determinant epsilon by the squared root-box extent.
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for &index in mesh.triangles.iter().flatten() {
        for (axis, value) in mesh.vertices[index as usize].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    let extent = f64::from((0..3).map(|i| max[i] - min[i]).fold(0.0, f32::max));
    if extent > 0.0 {
        1e-6 / (extent * extent)
    } else {
        1e-6
    }
}

fn line_hits(mesh: &CutMesh, from: Vec3, to: Vec3, eps: f64) -> bool {
    // MeshRaycaster::intersects_line uses rays in both directions, not a segment.
    let delta = sub3(to, from);
    let length = dot3(delta, delta).sqrt();
    if length == 0.0 || !length.is_finite() {
        return false;
    }
    let direction = delta.map(|v| v / length);
    let reverse = direction.map(|v| -v);
    mesh.triangles.iter().any(|triangle| {
        let vertices = triangle.map(|index| mesh.vertices[index as usize].map(f64::from));
        [direction, reverse]
            .into_iter()
            .any(|ray| intersect_triangle(from, ray, vertices, eps).is_some_and(|t| t > 0.0))
    })
}
