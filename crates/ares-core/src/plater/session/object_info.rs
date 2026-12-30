//! `ObjectList::update_selections_on_canvas` (`GUI_ObjectList.cpp:5287-5401`),
//! `Selection::update_type` (`Selection.cpp:2317-2543`) and
//! `Plater::show_object_info` (`Plater.cpp:23757-23852`) with the
//! notification's marker-stripped text (`NotificationManager.cpp:530-550`).

use super::PlaterSession;
use crate::project::{ProjectObject, ProjectVolumeType};
use crate::{Point3d, SliceError, Transform3d};

/// One selected object-list item: an object row (`instance` and `volume`
/// None), an instance row (only `instance`) or a volume row (`volume`, with
/// the selected instance or instance 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectInfoSelection {
    pub object: usize,
    pub instance: Option<usize>,
    pub volume: Option<usize>,
}

/// `fix_through_cgal` target of the object info `(Repair)` link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectInfoRepair {
    pub object: usize,
    pub volume: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectInfoReport {
    pub text: String,
    pub warning: bool,
    pub non_manifold_edges: usize,
    pub repair: Option<ObjectInfoRepair>,
}

mod selection;

use selection::{SelectionKind, SelectionMode};

impl PlaterSession {
    /// `Plater::show_object_info` for the selected object-list items, with
    /// type, mode and counts derived like `Selection::update_type`.
    pub fn selection_info(
        &self,
        selection: &[ObjectInfoSelection],
    ) -> Result<ObjectInfoReport, SliceError> {
        self.selection_info_inches(selection, false)
    }

    /// `Plater::show_object_info` with `use_inches` formatting.
    pub fn selection_info_inches(
        &self,
        selection: &[ObjectInfoSelection],
        use_inches: bool,
    ) -> Result<ObjectInfoReport, SliceError> {
        let state = self.selection_state(selection)?;
        let sel_count = state.volumes.len();
        if sel_count > 1 && state.kind != SelectionKind::SingleFullObject {
            let text = match state.mode {
                SelectionMode::Volume => {
                    format!("Number of currently selected parts: {sel_count}\n")
                }
                SelectionMode::Instance => {
                    format!(
                        "Number of currently selected objects: {}\n",
                        state.content.len()
                    )
                }
            };
            return Ok(plain(text));
        }
        let Some(object_idx) = state.single_object() else {
            return Ok(closed());
        };
        let item = self.object(object_idx)?;
        let Some(instance_idx) = state.single_instance() else {
            return Ok(closed());
        };
        if item.volumes().is_empty()
            || (state.kind == SelectionKind::SingleFullObject && item.instances().len() > 1)
            || !(self.is_single_full_instance(&state)? || state.kind == SelectionKind::SingleVolume)
        {
            return Ok(closed());
        }
        if instance_idx >= item.instances().len() {
            return Ok(closed());
        }
        if state.kind == SelectionKind::SingleVolume {
            let [volume] = state.volumes.as_slice() else {
                return Ok(closed());
            };
            self.part_line(object_idx, instance_idx, volume.volume, use_inches)
        } else {
            self.object_line(object_idx, instance_idx, use_inches)
        }
    }

    /// `Plater::show_object_info` for one object/instance/volume.
    pub fn object_info(
        &self,
        object: usize,
        instance: usize,
        volume: Option<usize>,
    ) -> Result<ObjectInfoReport, SliceError> {
        self.selection_info(&[ObjectInfoSelection {
            object,
            instance: Some(instance),
            volume,
        }])
    }

    /// `Plater::show_object_info` for one object/instance/volume with `use_inches`.
    pub fn object_info_inches(
        &self,
        object: usize,
        instance: usize,
        volume: Option<usize>,
        use_inches: bool,
    ) -> Result<ObjectInfoReport, SliceError> {
        self.selection_info_inches(
            &[ObjectInfoSelection {
                object,
                instance: Some(instance),
                volume,
            }],
            use_inches,
        )
    }

    fn object(&self, object: usize) -> Result<&ProjectObject, SliceError> {
        self.project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))
    }

    fn object_line(
        &self,
        object: usize,
        instance: usize,
        use_inches: bool,
    ) -> Result<ObjectInfoReport, SliceError> {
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
            LineMetrics {
                face_count,
                size: size_from(min, max),
                volume_value: f64::from(volume_value),
                health,
                repair: Some(ObjectInfoRepair {
                    object,
                    volume: None,
                }),
            },
            use_inches,
        ))
    }

    fn part_line(
        &self,
        object: usize,
        instance: usize,
        volume: usize,
        use_inches: bool,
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
            LineMetrics {
                face_count: part.mesh().triangles().len(),
                size: size_from(min, max),
                volume_value,
                health: part.mesh_health(),
                repair: Some(ObjectInfoRepair {
                    object,
                    volume: Some(volume),
                }),
            },
            use_inches,
        ))
    }
}

fn closed() -> ObjectInfoReport {
    ObjectInfoReport {
        text: String::new(),
        warning: false,
        non_manifold_edges: 0,
        repair: None,
    }
}

fn plain(text: String) -> ObjectInfoReport {
    ObjectInfoReport {
        text,
        warning: false,
        non_manifold_edges: 0,
        repair: None,
    }
}

struct LineMetrics {
    face_count: usize,
    size: [f64; 3],
    volume_value: f64,
    health: crate::project::MeshHealth,
    repair: Option<ObjectInfoRepair>,
}

fn line(mut text: String, metrics: LineMetrics, use_inches: bool) -> ObjectInfoReport {
    let LineMetrics {
        face_count,
        size,
        volume_value,
        health,
        repair,
    } = metrics;
    let koef = if use_inches {
        super::measure::MM_TO_IN
    } else {
        1.0
    };
    let (size_unit, volume_unit) = if use_inches {
        ("in", "in³")
    } else {
        ("mm", "mm³")
    };
    let size = size.map(|value| value * koef);
    text.push_str(&format!(
        "Size: {} x {} x {} {size_unit}\n",
        crate::ostream::ostream(size[0]),
        crate::ostream::ostream(size[1]),
        crate::ostream::ostream(size[2])
    ));
    text.push_str(&format!(
        "Volume: {} {volume_unit}\n",
        crate::ostream::ostream(volume_value * koef * koef * koef)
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
        repair,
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
