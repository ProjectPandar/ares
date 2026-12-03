//! An editable plater: the loaded project, its plate list and the GUI
//! edits on them. Slicing reads the edits (`PlaterSession::edits`).

use std::collections::{BTreeMap, BTreeSet};

use super::edits::{EditedPlate, PlaterEdits};
use super::plate_list::{BoundingBox, InstanceKey, PlateList, PlateModel};
use super::{eigen, selection};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, SliceError, Transform3d};

mod auto_orient;
mod import;
mod plates;
use super::arrange_job;

mod input;
pub(super) use input::SessionInput;

pub struct PlaterSession {
    input: SessionInput,
    import_info: Option<crate::ThreeMfImportInfo>,
    pub(super) project: Project,
    pub(super) filament_edits: super::FilamentEdits,
    pub(super) slot_changes: Vec<super::SlotEdit>,
    pub(super) next_filament_colour: usize,
    pub(super) plates: PlateList,
    /// `ModelInstance::arrange_order` by `(object_id, instance_id)`; 0 until an arrange.
    pub(super) arrange_orders: BTreeMap<(u32, u32), i32>,
    /// The project config's tower positions (`wipe_tower_x`, `wipe_tower_y`) once an edit set them.
    pub(super) wipe_tower: Option<super::arrange_job::TowerPositions>,
    /// `get_current_vendor_type` over the installed vendors (`set_installed_vendors`).
    pub(super) vendor_type: crate::profiles::VendorType,
    /// `PartPlateList::m_current_plate`.
    pub(super) current_plate: usize,
    /// By object id: its instance ids at load; every other instance is an "Add instance" copy.
    pub(super) loaded_instances: BTreeMap<u32, Vec<u32>>,
}

/// One plate of the session: its grid origin and instances.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaterPlate {
    pub origin: [f64; 2],
    /// `(object index, instance index)` pairs.
    pub instances: Vec<(usize, usize)>,
    /// The loaded plate (0-based) this plate is, `None` for an added plate.
    pub source: Option<usize>,
}

pub(super) struct Model<'a>(pub(super) &'a mut Project);

impl PlateModel for Model<'_> {
    fn keys(&self) -> Vec<InstanceKey> {
        keys(self.0)
    }
    fn convex_hull_bounding_box(&self, key: InstanceKey) -> BoundingBox {
        selection::instance_bounding_box(self.0, key)
    }
    fn valid_instance(&self, key: InstanceKey) -> bool {
        self.0
            .objects()
            .get(key.0)
            .is_some_and(|object| key.1 < object.instances().len())
    }
    fn translate(&mut self, key: InstanceKey, offset: [f64; 2]) {
        let mut rows = *self.0.objects()[key.0].instances()[key.1]
            .transform()
            .as_matrix();
        rows[0][3] += offset[0];
        rows[1][3] += offset[1];
        self.0
            .set_instance_transform(key.0, key.1, Transform3d::from_rows(rows));
    }
}

pub(super) fn keys(project: &Project) -> Vec<InstanceKey> {
    project
        .objects()
        .iter()
        .enumerate()
        .flat_map(|(object, item)| {
            (0..item.instances().len()).map(move |instance| (object, instance))
        })
        .collect()
}

impl PlaterSession {
    /// Loads a 3MF project (or STEP CAD model) with its plates.
    pub fn load(input: Vec<u8>) -> Result<Self, SliceError> {
        Self::load_detected(input)
    }

    /// Loads a model with selected presets onto an empty plate, centered on the bed and dropped
    /// when `request.placement` asks (`Plater::priv::load_model_objects`); the composed
    /// `printable_area` sizes the plates.
    pub async fn load_with_profiles<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let project = crate::profile_placed_project(&input, request).await?;
        Ok(Self::with_project(input, project))
    }

    pub(super) fn with_project(input: Vec<u8>, project: Project) -> Self {
        Self::from_source(SessionInput::Bytes(input), project)
    }

    pub(super) fn from_source(input: SessionInput, project: Project) -> Self {
        let plates = project
            .plates()
            .iter()
            .map(|plate| {
                plate
                    .instances()
                    .iter()
                    .filter_map(|identity| find_instance(&project, identity[0], identity[1]))
                    .collect::<BTreeSet<_>>()
            })
            .collect::<Vec<_>>();
        let settings = project.settings();
        let area = &settings.printer.remaining.printable_area.0;
        let mut shape = ([f64::MAX; 2], [f64::MIN; 2]);
        for point in area {
            shape.0 = [shape.0[0].min(point.x), shape.0[1].min(point.y)];
            shape.1 = [shape.1[0].max(point.x), shape.1[1].max(point.y)];
        }
        let size = crate::project::plate_dimensions(settings);
        let height = settings.printer.remaining.printable_height.0 as i32;
        let mut plates = PlateList::new(plates, size, height, shape);
        let loaded_instances = project
            .objects()
            .iter()
            .map(|object| {
                (
                    object.id(),
                    object
                        .instances()
                        .iter()
                        .map(|instance| instance.instance_id())
                        .collect(),
                )
            })
            .collect();
        // `load_from_3mf_structure` (`PartPlate.cpp:8559`).
        for (index, plate) in plates.plates.iter_mut().enumerate() {
            plate.locked = project.plate_locked(index);
        }
        Self {
            input,
            import_info: None,
            project,
            plates,
            arrange_orders: BTreeMap::new(),
            filament_edits: BTreeMap::new(),
            slot_changes: Vec::new(),
            next_filament_colour: 0,
            wipe_tower: None,
            vendor_type: crate::profiles::VendorType::Unknown,
            // The plater selects plate 0 after loading (`Plater.cpp:10222, 10229`).
            current_plate: 0,
            loaded_instances,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// `Plater::priv::load_files` (`Plater.cpp:9462-9481`): the loaded project config's
    /// `DynamicPrintConfig::validate()` (`under_cli` false) map, key to message, which the GUI
    /// shows as a warning while the project loads.
    pub fn invalid_values(&self) -> Result<std::collections::BTreeMap<String, String>, SliceError> {
        self.project
            .settings()
            .loaded_config_errors(&self.project.documents().project_settings_raw, true)
    }

    pub fn instance_transform(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<Transform3d, SliceError> {
        self.check(object, instance)?;
        Ok(self.project.objects()[object].instances()[instance].transform())
    }

    pub fn plates(&self) -> Vec<PlaterPlate> {
        self.plates
            .plates
            .iter()
            .enumerate()
            .map(|(index, plate)| PlaterPlate {
                origin: self.plates.plate_origin(index),
                instances: plate.instances.iter().copied().collect(),
                source: plate.source,
            })
            .collect()
    }

    /// Instances outside every plate (`PartPlateList::unprintable_plate`).
    pub fn unprintable_instances(&self) -> Vec<(usize, usize)> {
        self.plates.unprintable.instances.iter().copied().collect()
    }

    /// A move by `displacement` in world coordinates: `Selection::translate`
    /// then `GLCanvas3D::do_move` (`GLCanvas3D.cpp:4910-5001`).
    pub fn translate_instance(
        &mut self,
        object: usize,
        instance: usize,
        displacement: [f64; 3],
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let key = (object, instance);
        selection::translate(&mut self.project, key, displacement);
        self.plates
            .notify_instance_update(&Model(&mut self.project), key);
        if selection::drop_after_move(&mut self.project, key) {
            self.plates
                .notify_instance_update(&Model(&mut self.project), key);
        }
        Ok(())
    }

    /// The "Position" field (`GizmoObjectManipulation::change_position_value`,
    /// `GizmoObjectManipulation.cpp:309-341`): a move by the difference to the
    /// instance offset on `axis`.
    pub fn set_instance_position(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
        value: f64,
    ) -> Result<(), SliceError> {
        let axis = check_axis(axis)?;
        let offset = self.instance_transform(object, instance)?.as_matrix()[axis][3];
        let mut displacement = [0.0; 3];
        displacement[axis] = value - offset;
        self.translate_instance(object, instance, displacement)
    }

    /// A rotation by `rotation` (radians, `Geometry::rotation_transform` order)
    /// about the world axes: `Selection::rotate` then `GLCanvas3D::do_rotate`
    /// (`GLCanvas3D.cpp:5026-5110`). The gizmo rings and the relative rotation
    /// fields both rotate this way.
    pub fn lay_on_face_planes(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<Vec<super::LayOnFacePlane>, SliceError> {
        let instance_matrix = self.instance_transform(object, instance)?;
        Ok(super::lay_on_face_planes(
            &self.project.objects()[object],
            instance_matrix.without_translation(),
        ))
    }

    pub fn lay_on_face(
        &mut self,
        object: usize,
        instance: usize,
        normal: [f64; 3],
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let key = (object, instance);
        let old = self.project.objects()[object].instances()[instance].transform();
        let rotation = super::lay_on_face_rotation(normal, old.without_translation());
        let matrix = old.as_matrix();
        let offset = Transform3d::from_rows([
            [1., 0., 0., matrix[0][3]],
            [0., 1., 0., matrix[1][3]],
            [0., 0., 1., matrix[2][3]],
            [0., 0., 0., 1.],
        ]);
        self.project.set_instance_transform(
            object,
            instance,
            offset.then(rotation).then(old.without_translation()),
        );
        let bbox = selection::instance_bounding_box(&self.project, key);
        let mut placed = *self.project.objects()[object].instances()[instance]
            .transform()
            .as_matrix();
        placed[2][3] -= bbox.0[2];
        self.project
            .set_instance_transform(object, instance, Transform3d::from_rows(placed));
        self.plates
            .notify_instance_update(&Model(&mut self.project), key);
        Ok(())
    }

    pub fn rotate_instance(
        &mut self,
        object: usize,
        instance: usize,
        rotation: [f64; 3],
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let key = (object, instance);
        let min_z_before = selection::instance_bounding_box(&self.project, key).0[2];
        selection::rotate(&mut self.project, key, rotation);
        self.plates
            .notify_instance_update(&Model(&mut self.project), key);
        if selection::drop_after_transform(&mut self.project, key, min_z_before) {
            self.plates
                .notify_instance_update(&Model(&mut self.project), key);
        }
        Ok(())
    }

    /// The absolute rotation fields' values in degrees
    /// (`update_settings_value`, `GizmoObjectManipulation.cpp:120-122`).
    pub fn absolute_rotation(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<[f64; 3], SliceError> {
        let transform = self.instance_transform(object, instance)?;
        Ok(eigen::rotation_by_quaternion(transform).map(|radians| {
            let degrees = radians * (180.0 / std::f64::consts::PI);
            if degrees.abs() < 0.001 { 0.0 } else { degrees }
        }))
    }

    /// An absolute rotation field edit (`change_absolute_rotation_value`,
    /// `GizmoObjectManipulation.cpp:370-398`): a world rotation by the change.
    pub fn set_absolute_rotation(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
        degrees: f64,
    ) -> Result<(), SliceError> {
        let current = self.absolute_rotation(object, instance)?;
        let mut change = [0.0; 3];
        let axis = check_axis(axis)?;
        change[axis] = degrees - current[axis];
        self.rotate_instance(
            object,
            instance,
            change.map(|value| (std::f64::consts::PI / 180.0) * value),
        )
    }

    /// The project config's `wipe_tower_x`/`wipe_tower_y`, one entry per plate as the GUI's
    /// project export writes them: the loaded ones until an edit sets them.
    pub fn tower_positions(&self) -> (Vec<f64>, Vec<f64>) {
        self.wipe_tower.clone().unwrap_or_else(|| {
            let print = &self.project.settings().project.print;
            let values =
                |floats: &crate::OrcaFloats| floats.0.iter().map(|value| value.0).collect();
            (values(&print.wipe_tower_x), values(&print.wipe_tower_y))
        })
    }

    /// The edits slicing applies to the loaded input.
    pub fn edits(&self) -> PlaterEdits {
        let mut transforms = Vec::new();
        for object in self.project.objects() {
            for instance in object.instances() {
                transforms.push(((object.id(), instance.instance_id()), instance.transform()));
            }
        }
        let plates = self
            .plates
            .plates
            .iter()
            .map(|plate| EditedPlate {
                source: plate.source,
                instances: plate
                    .instances
                    .iter()
                    // A pair whose instance is gone is written with its object, its index and
                    // `identify_id` 0 (`bbs_3mf.cpp:8580-8600`): it still lists the object on the
                    // plate (`:2215-2221`) while naming no instance.
                    .filter_map(|&(object, instance)| {
                        let item = &self.project.objects()[object];
                        match item.instances().get(instance) {
                            Some(placed) => self.edited_plate_identity(placed),
                            None => Some([item.id(), instance as u32, 0]),
                        }
                    })
                    .collect(),
            })
            .collect();
        PlaterEdits {
            transforms,
            plates: Some(plates),
            object_order: Some(
                self.project
                    .objects()
                    .iter()
                    .map(|object| object.id())
                    .collect(),
            ),
            wipe_tower: self.wipe_tower.clone(),
            instances: self.instance_changes(),
            deleted_objects: self.deleted_objects(),
            layer_height_profiles: self.layer_height_profiles(),
            object_support: self
                .project
                .objects()
                .iter()
                .map(|object| (object.id(), object.object_overrides().enable_support))
                .collect(),
            filament: self.filament_edits.clone(),
            slot_changes: self.slot_changes.clone(),
        }
    }

    pub(super) fn check(&self, object: usize, instance: usize) -> Result<(), SliceError> {
        self.project
            .objects()
            .get(object)
            .and_then(|item| item.instances().get(instance))
            .map(|_| ())
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("no instance {instance} of object {object}"))
            })
    }
}

pub(super) fn check_axis(axis: usize) -> Result<usize, SliceError> {
    if axis < 3 {
        Ok(axis)
    } else {
        Err(SliceError::InvalidInput(format!("no axis {axis}")))
    }
}

fn find_instance(project: &Project, object_id: u32, instance_id: u32) -> Option<InstanceKey> {
    project
        .objects()
        .iter()
        .enumerate()
        .find_map(|(object, item)| {
            (item.id() == object_id)
                .then(|| {
                    item.instances()
                        .iter()
                        .position(|instance| instance.instance_id() == instance_id)
                })
                .flatten()
                .map(|instance| (object, instance))
        })
}
