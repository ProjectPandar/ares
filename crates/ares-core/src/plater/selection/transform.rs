//! One selection transform entry point for the `Selection::translate` / `rotate` /
//! `scale_and_translate` operations (`Selection.cpp:1279-1453, 1635-1712`) and the canvas
//! follow-up of `GLCanvas3D::do_move` / `do_rotate` / `do_scale` (`GLCanvas3D.cpp:5775-6140`).
//! Mode and volume keys are explicit and keep the original key order: object, part, instance.

use std::collections::BTreeSet;

use crate::SliceError;
use crate::plater::eigen::{rotation_transform, translation_transform};
use crate::plater::plate_list::InstanceKey;
use crate::plater::{CoordinateType, PlaterSession};

mod info;
mod scale;
mod volume;
pub(in crate::plater) use scale::scale_relative;

pub(crate) use info::selection_keys_of_instances;
use info::{SelectionInfo, instance_keys, selected_instances, selected_objects, selection_info};

/// One selected `GLVolume`: object, volume (part) and instance indices, ordered by object,
/// part and instance as the selection hits are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SelectionKey {
    pub object: usize,
    pub volume: usize,
    pub instance: usize,
}

impl SelectionKey {
    fn instance_key(self) -> InstanceKey {
        (self.object, self.instance)
    }
}

/// `Selection::EMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionMode {
    #[default]
    Instance,
    Volume,
}

/// One `Selection` transform operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectionOperation {
    /// `Selection::translate` by `displacement` in `coordinates`.
    Translate {
        displacement: [f64; 3],
        coordinates: CoordinateType,
    },
    /// `Selection::rotate` by world-axis Euler `radians` (`Geometry::rotation_transform`).
    Rotate { radians: [f64; 3] },
    /// `Selection::scale_and_translate` by `factor`; `absolute` is the panel's absolute scale
    /// (`GizmoObjectManipulation::do_scale` -> `TransformationType::Absolute`).
    Scale {
        factor: [f64; 3],
        coordinates: CoordinateType,
        absolute: bool,
    },
}

/// The world-space selection box and bounding sphere used to place the group handles
/// (`Selection::get_bounding_box`, `Selection::get_bounding_sphere`, `Selection.cpp:998-1010,
/// 1207-1236`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionGeometry {
    pub center: [f64; 3],
    pub size: [f64; 3],
    pub sphere_center: [f64; 3],
    pub sphere_radius: f64,
}

/// The validated selection of one `transform_selection` call.
pub(super) struct SelectionRequest<'a> {
    pub(super) mode: SelectionMode,
    pub(super) keys: &'a [SelectionKey],
    pub(super) info: &'a SelectionInfo,
}

impl PlaterSession {
    /// One selection transform (`Selection` translate / rotate / scale) used by the single
    /// instance calls as well. `mode` is explicit (`Selection::EMode`); `keys` are ordered
    /// object, part, instance.
    pub fn transform_selection(
        &mut self,
        mode: SelectionMode,
        keys: &[SelectionKey],
        operation: SelectionOperation,
    ) -> Result<(), SliceError> {
        let keys = self.validate_selection_keys(keys)?;
        let info = selection_info(&self.project, &keys);
        let request = SelectionRequest {
            mode,
            keys: &keys,
            info: &info,
        };
        match operation {
            SelectionOperation::Translate {
                displacement,
                coordinates,
            } => self.translate_selection_operation(&request, displacement, coordinates),
            SelectionOperation::Rotate { radians } => {
                self.rotate_selection_operation(&request, radians)
            }
            SelectionOperation::Scale {
                factor,
                coordinates,
                absolute,
            } => self.scale_selection_operation(&request, factor, coordinates, absolute),
        }
    }

    fn validate_selection_keys(
        &self,
        keys: &[SelectionKey],
    ) -> Result<Vec<SelectionKey>, SliceError> {
        if keys.is_empty() {
            return Err(SliceError::InvalidInput("no volumes selected".into()));
        }
        let mut sorted = BTreeSet::new();
        for &key in keys {
            let object = self.project.objects().get(key.object).ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no object {}", key.object))
            })?;
            if key.instance >= object.instances().len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no instance {} of object {}",
                    key.instance, key.object
                )));
            }
            if key.volume >= object.volumes().len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no volume {} of object {}",
                    key.volume, key.object
                )));
            }
            sorted.insert(key);
        }
        Ok(sorted.into_iter().collect())
    }

    /// The world-space box and bounding sphere of the selected volumes (`Selection::get_bounding_box`
    /// and `Selection::get_bounding_sphere`) for the group handles and panel.
    pub fn selection_geometry(
        &self,
        keys: &[SelectionKey],
    ) -> Result<SelectionGeometry, SliceError> {
        let keys = self.validate_selection_keys(keys)?;
        let bbox = volume::selection_box(&self.project, &keys);
        let size = std::array::from_fn(|axis| bbox.1[axis] - bbox.0[axis]);
        let center = std::array::from_fn(|axis| 0.5 * (bbox.0[axis] + bbox.1[axis]));
        let (sphere_center, sphere_radius) = volume::selection_sphere(&self.project, &keys);
        Ok(SelectionGeometry {
            center,
            size,
            sphere_center,
            sphere_radius,
        })
    }

    /// The white sinking contours of the selected volumes at the bed plane, flat xyz
    /// triangles in world coordinates (`GLVolume::SinkingContours::update`, `3DScene.cpp:146-185`).
    pub fn sinking_contour(&self, keys: &[SelectionKey]) -> Result<Vec<f32>, SliceError> {
        let keys = self.validate_selection_keys(keys)?;
        let mut out = Vec::new();
        for key in keys {
            let object = &self.project.objects()[key.object];
            let volume = &object.volumes()[key.volume];
            let world = object.instances()[key.instance]
                .transform()
                .then(volume.transform());
            let mesh = volume.mesh();
            let vertices: Vec<[f32; 3]> = mesh
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            for point in crate::sinking_contour_band(&vertices, mesh.triangles(), world)? {
                out.extend(point);
            }
        }
        Ok(out)
    }

    fn notify_volume_move(&mut self, keys: &[SelectionKey]) {
        for object in selected_objects(keys) {
            let instances = self.project.objects()[object].instances().len();
            for instance in 0..instances {
                self.notify_instance_update((object, instance), false);
            }
        }
    }

    fn translate_selection_operation(
        &mut self,
        request: &SelectionRequest<'_>,
        displacement: [f64; 3],
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let (mode, keys, info) = (request.mode, request.keys, request.info);
        if !displacement.iter().all(|value| value.is_finite()) {
            return Err(SliceError::InvalidInput(
                "translation displacement must be finite".into(),
            ));
        }
        match mode {
            SelectionMode::Instance => {
                let selected = selected_instances(keys);
                match coordinates {
                    CoordinateType::World => {
                        super::translate_selection(&mut self.project, &selected, displacement)
                    }
                    CoordinateType::Object => super::super::coordinates::translate_selection(
                        &mut self.project,
                        &selected,
                        displacement,
                        CoordinateType::Object,
                    ),
                }
                for key in &selected {
                    self.notify_instance_update(*key, false);
                }
            }
            SelectionMode::Volume => {
                let updates = if coordinates == CoordinateType::World {
                    let pivot = volume::selection_box_center(&self.project, keys);
                    volume::volume_transforms(
                        &self.project,
                        keys,
                        translation_transform(displacement),
                        pivot,
                        |_| false,
                    )?
                } else {
                    volume::translate_volume_object(&self.project, keys, displacement)
                };
                volume::apply_volume_transforms(&mut self.project, updates);
                volume::ensure_not_below_bed(&mut self.project, keys, info.kind.any_volume());
                self.notify_volume_move(keys);
            }
        }
        for key in instance_keys(&self.project) {
            if super::drop_after_move(&mut self.project, key) {
                self.notify_instance_update(key, false);
            }
        }
        Ok(())
    }

    fn rotate_selection_operation(
        &mut self,
        request: &SelectionRequest<'_>,
        radians: [f64; 3],
    ) -> Result<(), SliceError> {
        let (mode, keys) = (request.mode, request.keys);
        if !radians.iter().all(|value| value.is_finite()) {
            return Err(SliceError::InvalidInput(
                "rotation angles must be finite".into(),
            ));
        }
        let min_zs = self.min_zs();
        let objects = selected_objects(keys);
        match mode {
            SelectionMode::Instance => {
                let selected = selected_instances(keys);
                super::rotate(&mut self.project, &selected, radians);
            }
            SelectionMode::Volume => {
                let (pivot, _) = volume::selection_sphere(&self.project, keys);
                let updates = volume::volume_transforms(
                    &self.project,
                    keys,
                    rotation_transform(radians),
                    pivot,
                    |_| false,
                )?;
                volume::apply_volume_transforms(&mut self.project, updates);
            }
        }
        self.finish_transform(&objects, min_zs);
        Ok(())
    }

    fn scale_selection_operation(
        &mut self,
        request: &SelectionRequest<'_>,
        factor: [f64; 3],
        coordinates: CoordinateType,
        absolute: bool,
    ) -> Result<(), SliceError> {
        let (mode, keys) = (request.mode, request.keys);
        if !factor
            .iter()
            .all(|value| value.is_finite() && *value != 0.0)
        {
            return Err(SliceError::InvalidInput(
                "scale factor must be finite and non-zero".into(),
            ));
        }
        let relative =
            scale::relative_factor(&self.project, request, factor, coordinates, absolute);
        let min_zs = self.min_zs();
        let objects = selected_objects(keys);
        match (mode, coordinates) {
            (SelectionMode::Instance, CoordinateType::Object) => {
                scale::scale_object(&mut self.project, keys, relative)?
            }
            (SelectionMode::Volume, CoordinateType::Object) => {
                scale::scale_volume_object(&mut self.project, keys, relative)?
            }
            (_, _) => scale::scale_relative(&mut self.project, mode, keys, relative)?,
        }
        self.finish_transform(&objects, min_zs);
        Ok(())
    }
}
