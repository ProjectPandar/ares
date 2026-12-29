//! `Plater::show_object_info` (`Plater.cpp:23757-23852`) and the notification's
//! marker-stripped text (`NotificationManager.cpp:530-550`).

use super::PlaterSession;
use crate::project::{ProjectObject, ProjectVolumeType};
use crate::{Point3d, SliceError, Transform3d};

/// The object-list selection kinds `show_object_info` distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectInfoSelection {
    /// No line (empty selection or a whole multi-instance object).
    Closed,
    /// Whole object selected (object row): no line when it has several instances.
    Object { object: usize },
    /// One instance selected (instance row / single full instance).
    Instance { object: usize, instance: usize },
    /// One part/volume selected.
    Part {
        object: usize,
        instance: usize,
        volume: usize,
    },
    /// More than one selected object (Instance mode count).
    MultipleObjects(usize),
    /// More than one selected part (Volume mode count).
    MultipleParts(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectInfoReport {
    pub text: String,
    pub warning: bool,
    pub non_manifold_edges: usize,
}

impl PlaterSession {
    /// Selection info line with `<Error>` markers already removed (the text drawn
    /// by NotificationManager).
    pub fn selection_info(
        &self,
        selection: ObjectInfoSelection,
    ) -> Result<ObjectInfoReport, SliceError> {
        match selection {
            ObjectInfoSelection::Closed => Ok(closed()),
            ObjectInfoSelection::MultipleObjects(count) => Ok(plain(format!(
                "Number of currently selected objects: {count}\n"
            ))),
            ObjectInfoSelection::MultipleParts(count) => Ok(plain(format!(
                "Number of currently selected parts: {count}\n"
            ))),
            ObjectInfoSelection::Object { object } => {
                let item = self.object(object)?;
                if item.instances().len() > 1 {
                    return Ok(closed());
                }
                if item.instances().is_empty() {
                    return Ok(closed());
                }
                self.object_line(object, 0)
            }
            ObjectInfoSelection::Instance { object, instance } => {
                self.object_line(object, instance)
            }
            ObjectInfoSelection::Part {
                object,
                instance,
                volume,
            } => self.part_line(object, instance, volume),
        }
    }

    /// Single object/instance/volume selection info line (`Plater.cpp:23757-23852`).
    pub fn object_info(
        &self,
        object: usize,
        instance: usize,
        volume: Option<usize>,
    ) -> Result<ObjectInfoReport, SliceError> {
        match volume {
            Some(volume) => self.selection_info(ObjectInfoSelection::Part {
                object,
                instance,
                volume,
            }),
            None => self.selection_info(ObjectInfoSelection::Instance { object, instance }),
        }
    }

    fn object(&self, object: usize) -> Result<&ProjectObject, SliceError> {
        self.project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))
    }

    fn object_line(&self, object: usize, instance: usize) -> Result<ObjectInfoReport, SliceError> {
        let item = self.object(object)?;
        let instance_transform = item
            .instances()
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no instance {instance}")))?
            .transform();
        let mut face_count = 0;
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for part in item
            .volumes()
            .iter()
            .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
        {
            face_count += part.mesh().triangles().len();
            let matrix = instance_transform.then(part.transform());
            merge_bounds(&mut min, &mut max, part, matrix);
        }
        // `get_object_stl_stats` sums in float with instances[0] (Model.cpp:2638).
        let first_transform = item
            .instances()
            .first()
            .map(crate::ProjectInstance::transform)
            .unwrap_or(Transform3d::IDENTITY);
        let mut volume_value = 0.0_f32;
        for part in item
            .volumes()
            .iter()
            .filter(|part| part.volume_type() == ProjectVolumeType::ModelPart)
        {
            let matrix = first_transform.then(part.transform());
            volume_value +=
                (f64::from(part.mesh().stats_volume()) * matrix.linear_determinant().abs()) as f32;
        }
        let health = item.mesh_health();
        Ok(line(
            format!("Object name: {}\n", item.name()),
            face_count,
            size_from(min, max),
            f64::from(volume_value),
            health,
        ))
    }

    fn part_line(
        &self,
        object: usize,
        instance: usize,
        volume: usize,
    ) -> Result<ObjectInfoReport, SliceError> {
        let item = self.object(object)?;
        let instance_transform = item
            .instances()
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no instance {instance}")))?
            .transform();
        let part = item
            .volumes()
            .get(volume)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no volume {volume}")))?;
        let matrix = instance_transform.then(part.transform());
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        merge_bounds(&mut min, &mut max, part, matrix);
        let volume_value =
            f64::from(part.mesh().stats_volume()) * matrix.linear_determinant().abs();
        Ok(line(
            format!("Part name: {}\n", part.name()),
            part.mesh().triangles().len(),
            size_from(min, max),
            volume_value,
            part.mesh_health(),
        ))
    }
}

fn closed() -> ObjectInfoReport {
    ObjectInfoReport {
        text: String::new(),
        warning: false,
        non_manifold_edges: 0,
    }
}

fn plain(text: String) -> ObjectInfoReport {
    ObjectInfoReport {
        text,
        warning: false,
        non_manifold_edges: 0,
    }
}

fn line(
    mut text: String,
    face_count: usize,
    size: [f64; 3],
    volume_value: f64,
    health: crate::project::MeshHealth,
) -> ObjectInfoReport {
    text.push_str(&format!(
        "Size: {} x {} x {} mm\n",
        crate::ostream::ostream(size[0]),
        crate::ostream::ostream(size[1]),
        crate::ostream::ostream(size[2])
    ));
    text.push_str(&format!(
        "Volume: {} mm³\n",
        crate::ostream::ostream(volume_value)
    ));
    text.push_str(&format!("Triangles: {face_count}\n"));
    let non_manifold_edges = health.open_edges;
    let mut info_manifold = health.info_errors();
    if non_manifold_edges > 0 {
        info_manifold.push_str("\nTips:\nUse \"Fix Model\" to repair the mesh.");
    }
    // NotificationManager::PopNotification::count_lines strips the colour markers.
    text.push_str(&info_manifold);
    ObjectInfoReport {
        text,
        warning: non_manifold_edges > 0,
        non_manifold_edges,
    }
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
