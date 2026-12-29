//! `Plater::show_object_info` (`Plater.cpp:23756-23855`) for the object-info notification.

use super::PlaterSession;
use crate::project::ProjectVolumeType;
use crate::{Point3d, SliceError, Transform3d};

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectInfoReport {
    pub text: String,
    pub warning: bool,
    pub non_manifold_edges: usize,
}

impl PlaterSession {
    /// Single object/instance/volume selection info line, `<Error>` block and warning flag.
    pub fn object_info(
        &self,
        object: usize,
        instance: usize,
        volume: Option<usize>,
    ) -> Result<ObjectInfoReport, SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let instance_transform = item
            .instances()
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no instance {instance}")))?
            .transform();
        let (heading, face_count, size, volume_value, health) = match volume {
            Some(volume_index) => {
                let part = item.volumes().get(volume_index).ok_or_else(|| {
                    SliceError::InvalidInput(format!("there is no volume {volume_index}"))
                })?;
                let matrix = instance_transform.then(part.transform());
                let bounds = bounds(part, matrix);
                (
                    format!("Part name: {}\n", part.name()),
                    part.mesh().triangles().len(),
                    bounds,
                    f64::from(part.mesh().stats_volume()) * matrix.linear_determinant().abs(),
                    part.mesh_health(),
                )
            }
            None => {
                let mut min = [f64::INFINITY; 3];
                let mut max = [f64::NEG_INFINITY; 3];
                let mut face_count = 0;
                for part in item.volumes() {
                    face_count += part.mesh().triangles().len();
                    let matrix = instance_transform.then(part.transform());
                    merge_bounds(&mut min, &mut max, part, matrix);
                }
                let volume_value = item
                    .volumes()
                    .iter()
                    .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
                    .map(|part| {
                        let matrix = instance_transform.then(part.transform());
                        f64::from(part.mesh().stats_volume()) * matrix.linear_determinant().abs()
                    })
                    .sum();
                (
                    format!("Object name: {}\n", item.name()),
                    face_count,
                    size_from(min, max),
                    volume_value,
                    item.mesh_health(),
                )
            }
        };
        let mut text = heading;
        text.push_str(&format!(
            "Size: {} x {} x {} mm\n",
            number(size[0]),
            number(size[1]),
            number(size[2])
        ));
        text.push_str(&format!("Volume: {} mm³\n", number(volume_value)));
        text.push_str(&format!("Triangles: {face_count}\n"));
        let mut info_manifold = health.info_errors();
        let non_manifold_edges = health.open_edges;
        if non_manifold_edges > 0 {
            info_manifold.push_str("\nTips:\nUse \"Fix Model\" to repair the mesh.");
        }
        text.push_str(&format!("<Error>{info_manifold}</Error>"));
        Ok(ObjectInfoReport {
            text,
            warning: non_manifold_edges > 0,
            non_manifold_edges,
        })
    }
}

fn bounds(part: &crate::ProjectVolume, matrix: Transform3d) -> [f64; 3] {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    merge_bounds(&mut min, &mut max, part, matrix);
    size_from(min, max)
}

fn merge_bounds(
    min: &mut [f64; 3],
    max: &mut [f64; 3],
    part: &crate::ProjectVolume,
    matrix: Transform3d,
) {
    let mut merge = |point: Point3d| {
        let point = matrix.transform_point(point);
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    };
    if let Some(hull) = part.mesh().convex_hull_3d() {
        for vertex in &hull.vertices {
            merge(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
        }
    } else {
        for vertex in part.mesh().vertices() {
            merge(*vertex);
        }
    }
}

fn size_from(min: [f64; 3], max: [f64; 3]) -> [f64; 3] {
    if min[0].is_finite() {
        [max[0] - min[0], max[1] - min[1], max[2] - min[2]]
    } else {
        [0.0; 3]
    }
}

fn number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}
