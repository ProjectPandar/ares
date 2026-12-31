//! `TextureDisplacement.cpp:2499-2518, 3549-3601`: vertex normals, patch and bake frames.

use crate::texture_bake::IndexedTriangleSet;

use super::Transform3d;

type Vec3f = [f32; 3];
type Vec3d = [f64; 3];

#[inline]
fn sub(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn add(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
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
fn squared_norm(v: Vec3f) -> f32 {
    v[0] * v[0] + (v[1] * v[1] + v[2] * v[2])
}

#[inline]
fn norm(v: Vec3f) -> f32 {
    squared_norm(v).sqrt()
}

#[inline]
fn normalized(v: Vec3f) -> Vec3f {
    let l = norm(v);
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

pub fn texture_displacement_vertex_normals(mesh: &IndexedTriangleSet) -> Vec<Vec3f> {
    let mut normals = vec![[0.0f32; 3]; mesh.vertices.len()];
    for tri in &mesh.indices {
        let (a, b, c) = (
            mesh.vertices[tri[0] as usize],
            mesh.vertices[tri[1] as usize],
            mesh.vertices[tri[2] as usize],
        );
        let area_weighted_normal = cross(sub(b, a), sub(c, a));
        for &vi in tri {
            let slot = &mut normals[vi as usize];
            *slot = add(*slot, area_weighted_normal);
        }
    }
    for n in &mut normals {
        let len = norm(*n);
        *n = if len > 1e-8 {
            normalized(*n)
        } else {
            [0.0, 0.0, 1.0]
        };
    }
    normals
}

pub fn texture_displacement_patch_frame(
    patch: &IndexedTriangleSet,
    vertex_normals: &[Vec3f],
) -> (Vec3f, Vec3f, Vec3f) {
    let mut normal_sum = [0.0f32; 3];
    let mut centroid_sum = [0.0f32; 3];
    let mut count = 0i32;
    for tri in &patch.indices {
        for &vi in tri {
            centroid_sum = add(centroid_sum, patch.vertices[vi as usize]);
            count += 1;
            if (vi as usize) < vertex_normals.len() {
                normal_sum = add(normal_sum, vertex_normals[vi as usize]);
            }
        }
    }
    let average_normal = if norm(normal_sum) > 1e-8 {
        normalized(normal_sum)
    } else {
        [0.0, 0.0, 1.0]
    };
    let center = if count > 0 {
        let c = count as f32;
        [
            centroid_sum[0] / c,
            centroid_sum[1] / c,
            centroid_sum[2] / c,
        ]
    } else {
        [0.0, 0.0, 0.0]
    };
    if count == 0 {
        return (center, [0.0, 0.0, 1.0], average_normal);
    }
    let an = [
        average_normal[0].abs(),
        average_normal[1].abs(),
        average_normal[2].abs(),
    ];
    let axis = if an[0] <= an[1] && an[0] <= an[2] {
        [1.0, 0.0, 0.0]
    } else if an[1] <= an[0] && an[1] <= an[2] {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    (center, axis, average_normal)
}

pub fn texture_displacement_bake_frame(
    volume_to_world: &Transform3d,
    anchor: Option<Vec3d>,
) -> Transform3d {
    let a = anchor.unwrap_or_else(|| volume_to_world.translation());
    let mut translation = Transform3d::identity();
    translation.matrix[0][3] = -a[0];
    translation.matrix[1][3] = -a[1];
    translation.matrix[2][3] = -a[2];
    translation.multiply(volume_to_world)
}

pub fn texture_displacement_volume_to_world(
    volume_matrix: &Transform3d,
    instance_matrix: Option<&Transform3d>,
) -> Transform3d {
    match instance_matrix {
        Some(instance) => instance.multiply(volume_matrix),
        None => *volume_matrix,
    }
}
