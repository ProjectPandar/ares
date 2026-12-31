//! `GLGizmoPainterBase::get_projected_mouse_positions` (v2.5.5 `GLGizmoPainterBase.cpp:547-660`):
//! grouping sampled ray hits by part, Douglas-Peucker simplification in the hit plane.

use super::paint::PaintSample;
use crate::{
    Point3d, Project, SliceError,
    geometry::{CoordinateScale, Point, simplification::douglas_peucker},
};

const EPSILON: f64 = 1e-4;

/// One consecutive part group after plane simplification: hits and their facets.
pub(super) struct Group {
    pub(super) volume: u32,
    pub(super) points: Vec<([f32; 3], usize)>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(a: [f64; 3]) -> [f64; 3] {
    let len = dot(a, a).sqrt();
    if len > 0.0 {
        [a[0] / len, a[1] / len, a[2] / len]
    } else {
        a
    }
}

struct Plane {
    origin: [f64; 3],
    first: [f64; 3],
    second: [f64; 3],
}

fn find_plane(points: &[[f64; 3]]) -> Option<Plane> {
    for index in 2..points.len() {
        let first_point = points[index - 2];
        let second_point = points[index - 1];
        let third_point = points[index];
        let first = sub(first_point, second_point);
        let second = sub(third_point, second_point);
        if dot(cross(first, second), cross(first, second)) > EPSILON * EPSILON {
            let first_n = normalize(first);
            let factor = dot(first, second) / dot(first, first);
            let second_n = normalize(sub(
                second,
                [first[0] * factor, first[1] * factor, first[2] * factor],
            ));
            return Some(Plane {
                origin: second_point,
                first: first_n,
                second: second_n,
            });
        }
    }
    None
}

/// `MeshRaycaster::get_closest_facet` (`MeshUtils.cpp:600-606`) over the AABB tree
/// (`AABBTreeIndirect.hpp:557-635`); `point` is the float projected hit.
pub fn closest_facet(vertices: &[Point3d], triangles: &[[u32; 3]], point: [f32; 3]) -> usize {
    // TriangleMesh stores vertices as float; the tree and the double closest-point test see those
    // float values (AABBMesh.cpp:24-32, MeshUtils.cpp:600-606).
    let vertices: Vec<[f32; 3]> = vertices
        .iter()
        .map(|vertex| [vertex.x as f32, vertex.y as f32, vertex.z as f32])
        .collect();
    crate::project::facets_annotation::closest_facet(&vertices, triangles, point)
}

fn process_group(
    vertices: &[Point3d],
    triangles: &[[u32; 3]],
    samples: &[&PaintSample],
    radius: f32,
) -> Vec<([f32; 3], usize)> {
    let points: Vec<[f64; 3]> = samples
        .iter()
        .map(|sample| sample.hit.map(f64::from))
        .collect();
    if samples.len() <= 2 {
        return samples
            .iter()
            .map(|sample| (sample.hit, sample.triangle))
            .collect();
    }
    if samples
        .iter()
        .all(|sample| sample.triangle == samples[0].triangle)
    {
        let first = samples[0];
        let last = samples[samples.len() - 1];
        return vec![(first.hit, first.triangle), (last.hit, last.triangle)];
    }
    let Some(plane) = find_plane(&points) else {
        let first = samples[0];
        let last = samples[samples.len() - 1];
        return vec![(first.hit, first.triangle), (last.hit, last.triangle)];
    };
    let scale = CoordinateScale::Normal;
    let scattered: Vec<Point> = points
        .iter()
        .map(|point| {
            let diff = sub(*point, plane.origin);
            let x = dot(plane.first, diff);
            let y = dot(plane.second, diff);
            Point::new(
                scale
                    .checked_scale_rounded(x)
                    .expect("finite plane coordinate"),
                scale
                    .checked_scale_rounded(y)
                    .expect("finite plane coordinate"),
            )
        })
        .collect();
    let tolerance = scale.scaled_delta(f64::from(radius)) / 10.0;
    douglas_peucker(&scattered, tolerance)
        .into_iter()
        .map(|point| {
            let x = scale.unscale(point.x());
            let y = scale.unscale(point.y());
            let new_point = [
                (plane.origin[0] + x * plane.first[0] + y * plane.second[0]) as f32,
                (plane.origin[1] + x * plane.first[1] + y * plane.second[1]) as f32,
                (plane.origin[2] + x * plane.first[2] + y * plane.second[2]) as f32,
            ];
            (new_point, closest_facet(vertices, triangles, new_point))
        })
        .collect()
}

pub(super) fn project_groups(
    project: &Project,
    object: u32,
    instance: usize,
    samples: &[PaintSample],
    radius: f32,
) -> Result<Vec<Group>, SliceError> {
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    let object = project
        .objects()
        .iter()
        .find(|candidate| candidate.id() == object)
        .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
    if instance >= object.instances().len() {
        return Err(SliceError::InvalidInput("No such instance".into()));
    }
    let mut groups = Vec::new();
    let mut start = 0usize;
    while start < samples.len() {
        let volume = samples[start].volume;
        let mut end = start + 1;
        while end < samples.len() && samples[end].volume == volume {
            end += 1;
        }
        let part = object
            .volumes()
            .iter()
            .find(|part| {
                part.id() == volume && part.volume_type() == crate::ProjectVolumeType::ModelPart
            })
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        let mesh = part.mesh();
        let group: Vec<&PaintSample> = samples[start..end].iter().collect();
        let points = process_group(mesh.vertices(), mesh.triangles(), &group, radius);
        groups.push(Group { volume, points });
        start = end;
    }
    Ok(groups)
}
