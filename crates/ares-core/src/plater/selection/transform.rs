//! One selection transform entry point for the `Selection::translate` / `rotate` /
//! `scale_and_translate` operations (`Selection.cpp:1279-1453, 1635-1712`) and the canvas
//! follow-up of `GLCanvas3D::do_move` / `do_rotate` / `do_scale` (`GLCanvas3D.cpp:5775-6140`).
//! Mode and volume keys are explicit and keep the original key order: object, part, instance.

use std::collections::BTreeSet;

use crate::plater::eigen::{rotation_transform, translation_transform};
use crate::plater::plate_list::InstanceKey;
use crate::plater::{CoordinateType, PlaterSession};
use crate::{SliceError, Transform3d};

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

/// One volume instance's white sinking contour at the bed plane, flat xyz triangles in world coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct SinkingContour {
    pub object: usize,
    pub volume: usize,
    pub instance: usize,
    pub vertices: Vec<f32>,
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
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionGeometry {
    pub center: [f64; 3],
    pub size: [f64; 3],
    pub sphere_center: [f64; 3],
    pub sphere_radius: f64,
    pub axes: [[f64; 3]; 3],
    pub move_axes: Vec<[[f64; 3]; 3]>,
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

    /// The oriented selection box along the first selected volume's instance axes
    /// (`Selection::get_bounding_box_in_reference_system`, `Selection.cpp:1130-1206`) and
    /// `move_axes` for every selected copy in sorted key order (`Geometry.cpp:431-459`).
    pub fn selection_geometry(
        &self,
        keys: &[SelectionKey],
        coordinates: CoordinateType,
    ) -> Result<SelectionGeometry, SliceError> {
        let keys = self.validate_selection_keys(keys)?;
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let (axes, move_axes) = match coordinates {
            CoordinateType::World => (identity, vec![identity; keys.len()]),
            CoordinateType::Object => {
                let first = keys[0];
                let axes = crate::plater::coordinates::object_axes_for(
                    &self.project,
                    (first.object, first.instance),
                );
                let mut copies: Vec<(usize, usize)> = Vec::new();
                for key in &keys {
                    if !copies.contains(&(key.object, key.instance)) {
                        copies.push((key.object, key.instance));
                    }
                }
                let move_axes = copies
                    .iter()
                    .map(|&(object, instance)| {
                        crate::plater::coordinates::move_axes_for(&self.project, (object, instance))
                    })
                    .collect();
                (axes, move_axes)
            }
        };
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for key in &keys {
            let object = &self.project.objects()[key.object];
            let volume = &object.volumes()[key.volume];
            let world = object.instances()[key.instance]
                .transform()
                .then(volume.transform());
            let mesh = volume.mesh();
            let vertices: Vec<[f32; 3]> = if let Some(hull) = mesh.convex_hull_3d() {
                hull.vertices.clone()
            } else {
                mesh.vertices()
                    .iter()
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect()
            };
            for vertex in vertices {
                let p = world.transform_point(crate::Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                ));
                let world_point = [p.x, p.y, p.z];
                for axis in 0..3 {
                    let value = axes[axis][0] * world_point[0]
                        + axes[axis][1] * world_point[1]
                        + axes[axis][2] * world_point[2];
                    min[axis] = min[axis].min(value);
                    max[axis] = max[axis].max(value);
                }
            }
        }
        let size: [f64; 3] = std::array::from_fn(|axis| max[axis] - min[axis]);
        let mean: [f64; 3] = std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis]));
        let center: [f64; 3] = std::array::from_fn(|row| {
            axes[0][row] * mean[0] + axes[1][row] * mean[1] + axes[2][row] * mean[2]
        });
        let (sphere_center, sphere_radius) = volume::selection_sphere(&self.project, &keys);
        Ok(SelectionGeometry {
            center,
            size,
            sphere_center,
            sphere_radius,
            axes,
            move_axes,
        })
    }

    /// All white sinking contours at the bed plane (`GLVolume::SinkingContours::update`,
    /// `3DScene.cpp:146-185`): model parts whose transformed convex-hull box crosses the
    /// sinking threshold, one entry per volume instance in object/instance/volume order.
    pub fn sinking_contours(&self) -> Result<Vec<SinkingContour>, SliceError> {
        let mut out = Vec::new();
        for (object_index, object) in self.project.objects().iter().enumerate() {
            for (instance_index, instance) in object.instances().iter().enumerate() {
                instance_sinking_contours(
                    object_index,
                    instance_index,
                    instance,
                    object,
                    &mut out,
                )?;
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

fn instance_sinking_contours(
    object_index: usize,
    instance_index: usize,
    instance: &crate::ProjectInstance,
    object: &crate::ProjectObject,
    out: &mut Vec<SinkingContour>,
) -> Result<(), SliceError> {
    for (volume_index, volume) in object.volumes().iter().enumerate() {
        let contour = volume_sinking_contour(
            object_index,
            instance_index,
            volume_index,
            instance.transform(),
            volume,
        )?;
        if let Some(contour) = contour {
            out.push(contour);
        }
    }
    Ok(())
}

fn volume_sinking_contour(
    object: usize,
    instance_index: usize,
    volume_index: usize,
    instance: Transform3d,
    volume: &crate::ProjectVolume,
) -> Result<Option<SinkingContour>, SliceError> {
    if volume.volume_type() != crate::ProjectVolumeType::ModelPart {
        return Ok(None);
    }
    let world = instance.then(volume.transform());
    let mesh = volume.mesh();
    let Some((min_z, max_z)) = hull_z_range(mesh, world) else {
        return Ok(None);
    };
    let threshold = crate::plater::selection::SINKING_Z_THRESHOLD;
    if !(min_z < threshold && max_z >= 0.0) {
        return Ok(None);
    }
    let vertices: Vec<[f32; 3]> = mesh
        .vertices()
        .iter()
        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect();
    let mut flat = Vec::new();
    for point in crate::sinking_contour_band(&vertices, mesh.triangles(), world)? {
        flat.extend(point);
    }
    Ok((!flat.is_empty()).then_some(SinkingContour {
        object,
        volume: volume_index,
        instance: instance_index,
        vertices: flat,
    }))
}

fn hull_z_range(mesh: &crate::ProjectMesh, world: Transform3d) -> Option<(f64, f64)> {
    if let Some(hull) = mesh.convex_hull_3d() {
        let mut min_z = f64::MAX;
        let mut max_z = f64::MIN;
        for vertex in &hull.vertices {
            let z = world
                .transform_point(crate::Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                ))
                .z;
            min_z = min_z.min(z);
            max_z = max_z.max(z);
        }
        Some((min_z, max_z))
    } else {
        mesh.transformed_bounding_box(world)
            .map(|(min, max)| (min[2], max[2]))
    }
}
