//! `Orient.cpp:650-739` `orientation::orient_for_cooling`: rotate a primitive
//! mesh about Z so its largest overhang faces the cooling fan.

use super::super::eigen;
use crate::FanDirection;
use crate::geometry::mesh_normals::{dot, face_normal, facet_area};
use crate::scalar_math::sincosf;

/// `orient_for_cooling(TriangleMesh&, const FanDirection&)`.
pub(crate) fn orient_for_cooling(
    vertices: &mut [[f32; 3]],
    triangles: &[[u32; 3]],
    fan_dir: FanDirection,
) {
    let machine_cool_dir = match fan_dir {
        FanDirection::Undefined => return,
        FanDirection::Right => [1.0_f32, 0.0, 0.0],
        FanDirection::Left | FanDirection::Both => [-1.0_f32, 0.0, 0.0],
    };
    let normals: Vec<[f32; 3]> = triangles
        .iter()
        .map(|&[a, b, c]| {
            face_normal(
                vertices[a as usize],
                vertices[b as usize],
                vertices[c as usize],
            )
        })
        .collect();
    let projections: Vec<f32> = normals
        .iter()
        .map(|normal| dot(*normal, [0.0, 0.0, 1.0]))
        .collect();
    let weighted: Vec<f32> = triangles
        .iter()
        .enumerate()
        .map(|(index, &[a, b, c])| {
            let projection = projections[index];
            if projection < -0.6427_f32 && projection > -0.97_f32 {
                facet_area(
                    vertices[a as usize],
                    vertices[b as usize],
                    vertices[c as usize],
                ) * (1.0_f32 - projection)
            } else {
                0.0
            }
        })
        .collect();
    let mut best_direction = [0.0_f32; 3];
    let mut overhang_projected_max = 0.0_f32;
    let mut overhang_projected_origin = 0.0_f32;
    for sample in 0..180_u32 {
        let angle_deg = (f64::from(sample) * (360.0 / 180.0)) as f32;
        let angle_rad = (f64::from(angle_deg) * (std::f64::consts::PI / 180.0)) as f32;
        let (sin, cos) = sincosf::sin_cos(angle_rad);
        let cool_dir = [cos, sin, 0.0];
        let mut projected = 0.0_f32;
        for (index, normal) in normals.iter().enumerate() {
            let projection = dot(*normal, cool_dir);
            if weighted[index] > 0.0 && projection > 0.0 {
                projected += weighted[index] * projection;
            }
        }
        if projected > overhang_projected_max {
            overhang_projected_max = projected;
            best_direction = cool_dir;
        }
        if dot(cool_dir, machine_cool_dir) > 0.999 {
            overhang_projected_origin = projected;
        }
    }
    if (overhang_projected_origin - overhang_projected_max).abs() < 1.0_f32 {
        return;
    }
    let (axis, angle, _) = eigen::rotation_from_two_vectors(
        best_direction.map(f64::from),
        machine_cool_dir.map(f64::from),
    );
    let angle = angle as f32;
    if angle == 0.0_f32 {
        return;
    }
    let axis = eigen::normalized3(axis);
    let transform = eigen::angle_axis_transform(f64::from(angle), axis);
    for vertex in vertices {
        let rotated = transform.transform_point(crate::Point3d::new(
            f64::from(vertex[0]),
            f64::from(vertex[1]),
            f64::from(vertex[2]),
        ));
        *vertex = [rotated.x as f32, rotated.y as f32, rotated.z as f32];
    }
}
