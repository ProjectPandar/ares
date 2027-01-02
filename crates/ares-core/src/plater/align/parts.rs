//! Parts-mode Align and Distribute (`GLGizmoAlignment.cpp:627-730` parts
//! selection branches; see `docs/architecture/2026-12-22-plater-align-parts.md`).
//! The context menu passes World axes; the Move panel passes its World/Object choice.

use super::super::PlaterSession;
use super::super::plate_list::BoundingBox;
use super::frame;
use super::{AlignParent, AlignType, DistributeType, MIN_DISPLACEMENT};
use crate::CoordinateType;
use crate::{ProjectVolumeType, SliceError};

/// The upstream `Selection::EMode` distinction used by
/// `get_selected_part_volumes` (`GLGizmoAlignment.cpp:635-651`): Instance
/// mode moves only model parts, while Volume mode moves every selected volume
/// including modifiers and negative volumes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartsSelectionMode {
    Instance,
    Volume,
}

/// Parts-mode alignment operation: the selected-part box coordinate and
/// whether selected parts align among themselves or to their parent object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartsAlign {
    pub align_type: AlignType,
    pub parent: AlignParent,
    pub coordinates: CoordinateType,
}

/// Parts-mode distribute with its coordinate frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartsDistribute {
    pub distribute_type: DistributeType,
    pub coordinates: CoordinateType,
}

type Bounds = BoundingBox;

fn align_axis(align_type: AlignType) -> usize {
    match align_type {
        AlignType::XMin | AlignType::XMax | AlignType::XCenter => 0,
        AlignType::YMin | AlignType::YMax | AlignType::YCenter => 1,
        AlignType::ZMin | AlignType::ZMax | AlignType::ZCenter => 2,
    }
}

fn align_is_min(align_type: AlignType) -> bool {
    matches!(
        align_type,
        AlignType::XMin | AlignType::YMin | AlignType::ZMin
    )
}

fn align_is_center(align_type: AlignType) -> bool {
    matches!(
        align_type,
        AlignType::XCenter | AlignType::YCenter | AlignType::ZCenter
    )
}

fn distribute_axis(distribute_type: DistributeType) -> usize {
    match distribute_type {
        DistributeType::X => 0,
        DistributeType::Y => 1,
        DistributeType::Z => 2,
    }
}

/// `get_current_coord` (`GLGizmoAlignment.cpp:544-568`): the min, max or
/// center of a box on the align type's axis.
fn coordinate(bbox: Bounds, align_type: AlignType) -> f64 {
    let axis = align_axis(align_type);
    if align_is_center(align_type) {
        (bbox.0[axis] + bbox.1[axis]) * 0.5
    } else if align_is_min(align_type) {
        bbox.0[axis]
    } else {
        bbox.1[axis]
    }
}

fn extremum(boxes: &[Bounds], align_type: AlignType) -> f64 {
    if align_is_min(align_type) {
        boxes
            .iter()
            .map(|&bbox| coordinate(bbox, align_type))
            .fold(f64::MAX, f64::min)
    } else {
        boxes
            .iter()
            .map(|&bbox| coordinate(bbox, align_type))
            .fold(f64::MIN, f64::max)
    }
}

fn merge(bounds: &mut Bounds, other: Bounds) {
    for axis in 0..3 {
        bounds.0[axis] = bounds.0[axis].min(other.0[axis]);
        bounds.1[axis] = bounds.1[axis].max(other.1[axis]);
    }
}

fn union(boxes: &[Bounds]) -> Bounds {
    let mut bounds = ([f64::MAX; 3], [f64::MIN; 3]);
    for &bbox in boxes {
        merge(&mut bounds, bbox);
    }
    bounds
}

impl PlaterSession {
    /// Aligns selected parts of one object instance. `AlignParent::Selection`
    /// aligns within the selected volumes (`align_parent=false`), while
    /// `AlignParent::Plate` aligns them to the parent object's model-part box
    /// (`align_parent=true`, `get_parent_box` parts branch `:666-670`) and
    /// mirrors upstream `is_parts_selection(true)`: it requires Volume mode.
    /// Cut objects are refused (`get_items_count` parts branch `:727-730`).
    /// Parts do not run the Instance-mode Auto-Drop or same-plate gates
    /// (`:732-764`); Z aligns translate even with Auto-Drop on.
    pub fn align_parts(
        &mut self,
        (object, instance): (usize, usize),
        volumes: &[usize],
        mode: PartsSelectionMode,
        align: PartsAlign,
    ) -> Result<(), SliceError> {
        let coordinates = align.coordinates;
        self.check(object, instance)?;
        if align.parent == AlignParent::Plate && mode == PartsSelectionMode::Instance {
            return Err(SliceError::InvalidInput(
                "aligning parts to the parent requires volume selection".to_string(),
            ));
        }
        let selected = self.part_selection(object, volumes, mode)?;
        let minimum = if align.parent == AlignParent::Plate {
            1
        } else {
            2
        };
        if selected.len() < minimum {
            return Err(SliceError::InvalidInput(format!(
                "aligning parts requires at least {minimum} selected volumes"
            )));
        }
        let key = (object, instance);
        let basis = frame::basis(&self.project, key, coordinates);
        let boxes: Vec<Bounds> = selected
            .iter()
            .map(|&volume| frame::volume_box_in_frame(&self.project, key, volume, basis))
            .collect();
        let selection_box = union(&boxes);
        let axis = align_axis(align.align_type);
        if align.parent == AlignParent::Plate {
            let parent_box = frame::instance_box_in_frame(&self.project, key, basis);
            let shift = coordinate(parent_box, align.align_type)
                - coordinate(selection_box, align.align_type);
            if align_is_center(align.align_type) || shift.abs() > MIN_DISPLACEMENT {
                self.translate_volumes(
                    key,
                    &selected,
                    frame::axis_displacement(basis, axis, shift),
                )?;
            }
            self.finish_parts_edit(object)?;
            self.drop_after_alignment()?;
            return Ok(());
        }
        if align_is_center(align.align_type) {
            let reference = coordinate(selection_box, align.align_type);
            for (&volume, &bounds) in selected.iter().zip(&boxes) {
                let shift = reference - coordinate(bounds, align.align_type);
                self.translate_volumes(
                    key,
                    &[volume],
                    frame::axis_displacement(basis, axis, shift),
                )?;
            }
            self.finish_parts_edit(object)?;
            self.drop_after_alignment()?;
            return Ok(());
        }
        let reference = extremum(&boxes, align.align_type);
        for (&volume, &bounds) in selected.iter().zip(&boxes) {
            let shift = reference - coordinate(bounds, align.align_type);
            if shift.abs() > MIN_DISPLACEMENT {
                self.translate_volumes(
                    key,
                    &[volume],
                    frame::axis_displacement(basis, axis, shift),
                )?;
            }
        }
        self.finish_parts_edit(object)?;
        self.drop_after_alignment()?;
        Ok(())
    }

    /// Distributes selected parts of one object instance (`distribute_objects_generic`
    /// parts branch `GLGizmoAlignment.cpp:450-497`). At least three volumes are
    /// required. Entries sort by box center on the axis; the first sorted volume's
    /// width and the last sorted volume's width inset the selection box extremes to
    /// get the endpoint centers, and only interior entries move to equally spaced
    /// targets when the offset exceeds `1e-6`.
    pub fn distribute_parts(
        &mut self,
        (object, instance): (usize, usize),
        volumes: &[usize],
        mode: PartsSelectionMode,
        distribute: PartsDistribute,
    ) -> Result<(), SliceError> {
        let coordinates = distribute.coordinates;
        let distribute_type = distribute.distribute_type;
        self.check(object, instance)?;
        let selected = self.part_selection(object, volumes, mode)?;
        if selected.len() < 3 {
            return Err(SliceError::InvalidInput(
                "distributing parts requires at least three selected volumes".to_string(),
            ));
        }
        let key = (object, instance);
        let basis = frame::basis(&self.project, key, coordinates);
        let boxes: Vec<Bounds> = selected
            .iter()
            .map(|&volume| frame::volume_box_in_frame(&self.project, key, volume, basis))
            .collect();
        let axis = distribute_axis(distribute_type);
        let mut entries: Vec<(usize, f64)> = boxes
            .iter()
            .enumerate()
            .map(|(index, bbox)| (index, (bbox.0[axis] + bbox.1[axis]) * 0.5))
            .collect();
        entries.sort_by(|a, b| a.1.total_cmp(&b.1));
        let selection_box = union(&boxes);
        let extent = |bbox: Bounds| bbox.1[axis] - bbox.0[axis];
        let left_width = extent(boxes[entries[0].0]);
        let right_width = extent(boxes[entries[entries.len() - 1].0]);
        let min_center = selection_box.0[axis] + left_width * 0.5;
        let max_center = selection_box.1[axis] - right_width * 0.5;
        let interval = (max_center - min_center) / (entries.len() - 1) as f64;
        for (position, &(box_index, current)) in
            entries.iter().enumerate().skip(1).take(entries.len() - 2)
        {
            let offset = min_center + position as f64 * interval - current;
            if offset.abs() > MIN_DISPLACEMENT {
                let volume = selected[box_index];
                self.translate_volumes(
                    key,
                    &[volume],
                    frame::axis_displacement(basis, axis, offset),
                )?;
            }
        }
        self.finish_parts_edit(object)?;
        self.drop_after_alignment()?;
        Ok(())
    }

    fn part_selection(
        &self,
        object: usize,
        volumes: &[usize],
        mode: PartsSelectionMode,
    ) -> Result<Vec<usize>, SliceError> {
        let source = &self.project.objects()[object];
        if source.is_cut() {
            return Err(SliceError::InvalidInput(
                "parts of a cut object cannot be moved".to_string(),
            ));
        }
        let mut selected = Vec::new();
        for &index in volumes {
            let volume = source.volumes().get(index).ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {index} of object {object}"))
            })?;
            if selected.contains(&index) {
                continue;
            }
            if mode == PartsSelectionMode::Volume
                || volume.volume_type() == ProjectVolumeType::ModelPart
            {
                selected.push(index);
            }
        }
        Ok(selected)
    }

    pub(in crate::plater) fn translate_volumes(
        &mut self,
        (object, instance): (usize, usize),
        volumes: &[usize],
        displacement: [f64; 3],
    ) -> Result<(), SliceError> {
        for &volume in volumes {
            self.project
                .translate_volume(object, instance, volume, displacement)?;
        }
        Ok(())
    }

    /// `finish_operation(true)` (`GLGizmoAlignment.cpp:709-718`): the moved
    /// volumes are shared by every copy of the object in the model, all
    /// instances are notified to the plate list (`GLCanvas3D.cpp:5724-5731`),
    /// and session slicing carries the edited object from `PlaterEdits`.
    pub(in crate::plater) fn finish_parts_edit(
        &mut self,
        object: usize,
    ) -> Result<(), crate::SliceError> {
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        let instances = self.project.objects()[object].instances().len();
        for instance in 0..instances {
            self.notify_instance_update((object, instance), false)?;
        }
        Ok(())
    }
}
