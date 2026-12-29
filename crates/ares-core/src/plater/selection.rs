//! Instance-mode `Selection` edits and the canvas follow-up that writes
//! them to the model (`GLCanvas3D::do_move` / `do_rotate` / `do_scale`).

use std::collections::BTreeSet;

use super::eigen::{rotation_transform, scale_transform, translation_transform};
use super::min_sphere;
use super::plate_list::{BoundingBox, InstanceKey};
use super::transformation::without_scaling_factor;
use crate::{Point3d, Project, ProjectVolumeType, Transform3d};

mod sync;

pub(super) use sync::ensure_not_below_bed;
pub(super) use sync::{SyncRotationType, synchronize_unselected_instances};

/// `SINKING_Z_THRESHOLD` (`Model.hpp:1781`, a `float`).
pub(super) const SINKING_Z_THRESHOLD: f64 = -0.001_f32 as f64;
/// `SINKING_MIN_Z_THRESHOLD` (`Model.hpp:1968`): the floating-part threshold of
/// `Plater::priv::split_object` (`Plater.cpp:11016`).
pub(super) const SINKING_MIN_Z_THRESHOLD: f64 = 0.05;

/// `Selection::EMode` for a scaling selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionScaleMode {
    #[default]
    Instance,
    Volume,
}

type VolumeKey = (usize, usize, usize);

/// `Selection::get_bounding_box()` over selected volume meshes (world vertices).
fn volume_selection_box(project: &Project, keys: &BTreeSet<VolumeKey>) -> BoundingBox {
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for &(object, instance, volume) in keys {
        let Some(instance) = project
            .objects()
            .get(object)
            .and_then(|o| o.instances().get(instance))
        else {
            continue;
        };
        let Some(volume) = project
            .objects()
            .get(object)
            .and_then(|o| o.volumes().get(volume))
        else {
            continue;
        };
        let world = instance.transform().then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let p = world.transform_point(*vertex);
            for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
                bbox.0[axis] = bbox.0[axis].min(value);
                bbox.1[axis] = bbox.1[axis].max(value);
            }
        }
    }
    bbox
}

/// `Selection::scale` / `Selection::scale_and_translate` world-relative joint scale
/// (`Selection.cpp:1627-1706`, `transform_instance_relative` :3372, `transform_volume_relative` :3389).
/// Instance mode scales each selected instance around the joint selection box centre and
/// synchronizes the object's other instances; Volume mode scales only the selected volumes.
pub(super) fn scale_selection(
    project: &mut Project,
    mode: SelectionScaleMode,
    keys: &BTreeSet<VolumeKey>,
    relative: [f64; 3],
) -> Option<()> {
    if keys.is_empty() {
        return Some(());
    }
    let objects: BTreeSet<usize> = keys.iter().map(|&(o, _, _)| o).collect();
    match mode {
        SelectionScaleMode::Instance => {
            let instances: BTreeSet<InstanceKey> = keys.iter().map(|&(o, i, _)| (o, i)).collect();
            let pivot = selection_bounding_box_center(project, &instances);
            let trafo = translation_transform(pivot)
                .then(scale_transform(relative))
                .then(translation_transform(pivot.map(|value| -value)));
            let mut old_transforms = Vec::new();
            for &(object, instance) in &instances {
                let old = project
                    .objects()
                    .get(object)?
                    .instances()
                    .get(instance)?
                    .transform();
                project.set_instance_transform(object, instance, trafo.then(old));
                old_transforms.push(((object, instance), old));
            }
            synchronize_unselected_instances(project, &old_transforms, SyncRotationType::General);
        }
        SelectionScaleMode::Volume => {
            let pivot = if keys.len() == 1 {
                None
            } else {
                let box_ = volume_selection_box(project, keys);
                Some(std::array::from_fn::<f64, 3, _>(|axis| {
                    0.5 * (box_.0[axis] + box_.1[axis])
                }))
            };
            let scale = scale_transform(relative);
            for &(object, instance, volume) in keys {
                let inst = project
                    .objects()
                    .get(object)?
                    .instances()
                    .get(instance)?
                    .transform();
                let vol = project
                    .objects()
                    .get(object)?
                    .volumes()
                    .get(volume)?
                    .transform();
                let inst_pivot = if let Some(pivot) = pivot {
                    let inv = inst.try_inverse_affine()?;
                    let p = inv.transform_point(Point3d::new(pivot[0], pivot[1], pivot[2]));
                    [p.x, p.y, p.z]
                } else {
                    super::transformation::get_offset(vol)
                };
                let no_offset = inst.without_translation();
                let inverse = no_offset.try_inverse_affine()?;
                let trafo = translation_transform(inst_pivot)
                    .then(inverse)
                    .then(scale)
                    .then(no_offset)
                    .then(translation_transform(inst_pivot.map(|value| -value)));
                project.set_volume_transform(object, volume, trafo.then(vol));
            }
            let _ = objects;
        }
    }
    Some(())
}

pub(super) fn instance_transform(
    project: &Project,
    (object, instance): InstanceKey,
) -> Transform3d {
    project.objects()[object].instances()[instance].transform()
}

/// `Selection::translate(object, instance, displacement)`
/// (`Selection.cpp:1758-1772`): that instance alone moves.
pub(super) fn translate(project: &mut Project, key: InstanceKey, displacement: [f64; 3]) {
    let selected = BTreeSet::from([key]);
    let trafo = translation_about_center(project, &selected, displacement);
    pretransform(project, &selected, trafo);
}

/// `Selection::translate` for full instances in world coordinates
/// (`Selection.cpp:1279-1341`): the move, then the height of the object's
/// other instances and the bed limit.
pub(super) fn translate_selection(
    project: &mut Project,
    selected: &BTreeSet<InstanceKey>,
    displacement: [f64; 3],
) {
    let trafo = translation_about_center(project, selected, displacement);
    let old = pretransform(project, selected, trafo);
    synchronize_unselected_instances(project, &old, SyncRotationType::None);
    ensure_not_below_bed(project);
}

/// `transform_instance_relative` (`Selection.cpp:3364-3372`) of a translation:
/// `T(c) · T(d) · T(-c)` with `c` the dragging centre.
fn translation_about_center(
    project: &Project,
    selected: &BTreeSet<InstanceKey>,
    displacement: [f64; 3],
) -> Transform3d {
    let center = selection_bounding_box_center(project, selected);
    translation_transform(center)
        .then(translation_transform(displacement))
        .then(translation_transform(center.map(|value| -value)))
}

/// `trafo · M` for every selected instance; returns each with its old `M`.
fn pretransform(
    project: &mut Project,
    selected: &BTreeSet<InstanceKey>,
    trafo: Transform3d,
) -> Vec<(InstanceKey, Transform3d)> {
    selected
        .iter()
        .map(|&key| {
            let old = instance_transform(project, key);
            project.set_instance_transform(key.0, key.1, trafo.then(old));
            (key, old)
        })
        .collect()
}

/// `Selection::rotate` for full instances in world coordinates
/// (`Selection.cpp:1343-1391`): `T(p) · R · T(-p) · M` with `p` the
/// bounding-sphere pivot and `R` = `Geometry::rotation_transform(rotation)`.
/// The object's other instances follow a tilt but not a turn about Z (`:1425-1435`).
pub(super) fn rotate(project: &mut Project, selected: &BTreeSet<InstanceKey>, rotation: [f64; 3]) {
    let (pivot, _) = bounding_sphere(project, selected);
    let trafo = translation_transform(pivot)
        .then(rotation_transform(rotation))
        .then(translation_transform(pivot.map(|value| -value)));
    let old = pretransform(project, selected, trafo);
    let [x, y, z] = rotation.map(f64::abs);
    let sync = if z > x && z > y {
        SyncRotationType::None
    } else {
        SyncRotationType::General
    };
    synchronize_unselected_instances(project, &old, sync);
}

/// Whether a world `TransformationType` is absolute or relative.
#[derive(Clone, Copy)]
pub(super) enum TransformationType {
    Absolute,
    Relative,
}

/// `Selection::scale_and_translate` for a full instance in world coordinates without a translation
/// (`Selection.cpp:1627-1650`; `scale` `:1475-1478`, `mirror` `:1708-1712`): an absolute factor is
/// made relative through the full unscaled instance box, then applied about the dragging centre
/// (`transform_instance_relative`, `:3364-3372`, `setup_cache`'s centre `:2547`), and the object's
/// other instances are synchronized (`synchronize_unselected_instances(GENERAL)`, `:1693-1697,
/// 3045-3095`; a mirror's flipped handedness takes the same linear sync).
pub(super) fn scale(
    project: &mut Project,
    key: InstanceKey,
    (scale, transformation_type): ([f64; 3], TransformationType),
) {
    let relative: [f64; 3] = match transformation_type {
        TransformationType::Absolute => {
            let current_size = world_box_size(project, key);
            let original_size = unscaled_instance_box_size(project, key, false);
            std::array::from_fn(|axis| {
                if current_size[axis] > 0.0 {
                    original_size[axis] * scale[axis] / current_size[axis]
                } else {
                    1.0
                }
            })
        }
        TransformationType::Relative => scale,
    };
    let volumes = project.objects()[key.0].volumes().len();
    let keys: BTreeSet<VolumeKey> = (0..volumes).map(|v| (key.0, key.1, v)).collect();
    let _ = scale_selection(project, SelectionScaleMode::Instance, &keys, relative);
}

/// The size of `Selection::get_bounding_box_in_reference_system(World)`
/// (`Selection.cpp:1126-1196`): every volume's hull vertices in world coordinates.
pub(super) fn world_box_size(project: &Project, key: InstanceKey) -> [f64; 3] {
    let transform = instance_transform(project, key);
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in project.objects()[key.0].volumes() {
        let world = transform.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            merge(&mut bbox, world.transform_point(*vertex));
        }
    }
    size(bbox)
}

/// The size of `Selection::get_full_unscaled_instance_bounding_box` (`Selection.cpp:1050-1066`),
/// or with `model_parts_only` of `get_unscaled_instance_bounding_box` (`:1008-1027`): the
/// volumes' hulls through the instance matrix without its scaling factor.
pub(super) fn unscaled_instance_box_size(
    project: &Project,
    key: InstanceKey,
    model_parts_only: bool,
) -> [f64; 3] {
    let transform = without_scaling_factor(instance_transform(project, key));
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    let volumes = project.objects()[key.0]
        .volumes()
        .iter()
        .filter(|volume| !model_parts_only || volume.volume_type() == ProjectVolumeType::ModelPart);
    for volume in volumes {
        let matrix = transform.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            merge(&mut bbox, matrix.transform_point(*vertex));
        }
    }
    size(bbox)
}

fn size((min, max): BoundingBox) -> [f64; 3] {
    std::array::from_fn(|axis| max[axis] - min[axis])
}

/// `GLCanvas3D::do_move` (`GLCanvas3D.cpp:4970-4995`): an instance whose
/// lowest point is not sinking drops onto the bed.
pub(super) fn drop_after_move(project: &mut Project, key: InstanceKey) -> bool {
    let shift_z = instance_min_z(project, key);
    drop_by(project, key, shift_z, shift_z > SINKING_Z_THRESHOLD)
}

/// `GLCanvas3D::do_rotate` (`GLCanvas3D.cpp:5094-5110`) and `do_scale` (`:5949-5962`): as
/// `do_move`, also when the instance was not sinking before the edit.
pub(super) fn drop_after_transform(
    project: &mut Project,
    key: InstanceKey,
    min_z_before: f64,
) -> bool {
    let shift_z = instance_min_z(project, key);
    drop_by(
        project,
        key,
        shift_z,
        min_z_before >= SINKING_Z_THRESHOLD || shift_z > SINKING_Z_THRESHOLD,
    )
}

/// `ModelObject::translate_instance(i, (0, 0, -shift_z))` (`Model.cpp:1758-1764`).
fn drop_by(project: &mut Project, key: InstanceKey, shift_z: f64, allowed: bool) -> bool {
    if !(allowed && auto_drop(project, key) && shift_z != 0.0) {
        return false;
    }
    let mut rows = *instance_transform(project, key).as_matrix();
    rows[2][3] += -shift_z;
    project.set_instance_transform(key.0, key.1, Transform3d::from_rows(rows));
    true
}

fn auto_drop(project: &Project, (object, instance): InstanceKey) -> bool {
    project.objects()[object].instances()[instance].auto_drop()
}

/// `ModelObject::get_instance_min_z` (`Model.cpp:2313-2343`): the model
/// parts' hull points through the offset-free instance matrix, plus the
/// offset's Z.
pub(super) fn instance_min_z(project: &Project, key: InstanceKey) -> f64 {
    let transform = instance_transform(project, key);
    let no_offset = transform.without_translation();
    let mut min_z = f64::MAX;
    for volume in model_parts(project, key.0) {
        let matrix = no_offset.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            min_z = min_z.min(matrix.transform_point(*vertex).z);
        }
    }
    if min_z == f64::MAX {
        min_z = 0.0;
    }
    min_z + transform.as_matrix()[2][3]
}

/// `ModelObject::instance_bounding_box` (`Model.cpp:1607-1619`) and
/// `instance_convex_hull_bounding_box` (`:1628-1638`); the hull's extreme
/// points are mesh vertices, so both give this box.
pub(super) fn instance_bounding_box(project: &Project, key: InstanceKey) -> BoundingBox {
    let transform = instance_transform(project, key);
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in model_parts(project, key.0) {
        let matrix = transform.then(volume.transform());
        if let Some(hull) = volume.mesh().convex_hull_3d() {
            for &[x, y, z] in &hull.vertices {
                merge(
                    &mut bbox,
                    matrix.transform_point(Point3d::new(f64::from(x), f64::from(y), f64::from(z))),
                );
            }
        } else {
            for vertex in volume.mesh().vertices() {
                merge(&mut bbox, matrix.transform_point(*vertex));
            }
        }
    }
    bbox
}

fn model_parts(project: &Project, object: usize) -> impl Iterator<Item = &crate::ProjectVolume> {
    project.objects()[object]
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
}

/// `Selection::get_bounding_box().center()` (`Selection.cpp:2530`): every
/// selected volume's local box corners through its world matrix
/// (`GLVolume::transformed_bounding_box`).
pub(super) fn selection_bounding_box_center(
    project: &Project,
    selected: &BTreeSet<InstanceKey>,
) -> [f64; 3] {
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for &key in selected {
        let (min, max) = selection_bounding_box(project, key);
        for axis in 0..3 {
            bbox.0[axis] = bbox.0[axis].min(min[axis]);
            bbox.1[axis] = bbox.1[axis].max(max[axis]);
        }
    }
    std::array::from_fn(|axis| 0.5 * (bbox.0[axis] + bbox.1[axis]))
}

/// `Selection::get_bounding_box()` (`Selection.cpp:2530`) of a full instance.
pub(super) fn selection_bounding_box(project: &Project, key: InstanceKey) -> BoundingBox {
    let transform = instance_transform(project, key);
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for volume in project.objects()[key.0].volumes() {
        let mut local = ([f64::MAX; 3], [f64::MIN; 3]);
        for vertex in volume.mesh().vertices() {
            let vertex = [vertex.x as f32, vertex.y as f32, vertex.z as f32].map(f64::from);
            merge(&mut local, Point3d::new(vertex[0], vertex[1], vertex[2]));
        }
        let world = transform.then(volume.transform());
        for corner in 0..8 {
            let point = Point3d::new(
                if corner & 1 == 0 {
                    local.0[0]
                } else {
                    local.1[0]
                },
                if corner & 2 == 0 {
                    local.0[1]
                } else {
                    local.1[1]
                },
                if corner & 4 == 0 {
                    local.0[2]
                } else {
                    local.1[2]
                },
            );
            merge(&mut bbox, world.transform_point(point));
        }
    }
    bbox
}

/// `Selection::get_bounding_sphere` over every volume of the instances
/// (`Selection.cpp:1203-1236`): its centre and radius.
fn bounding_sphere(project: &Project, selected: &BTreeSet<InstanceKey>) -> ([f64; 3], f64) {
    let mut points = Vec::new();
    for &key in selected {
        let transform = instance_transform(project, key);
        for volume in project.objects()[key.0].volumes() {
            let world = transform.then(volume.transform());
            points.extend(volume.mesh().vertices().iter().map(|vertex| {
                let point = world.transform_point(*vertex);
                [point.x as f32, point.y as f32, point.z as f32]
            }));
        }
    }
    min_sphere::bounding_sphere(&points)
}

fn merge(bbox: &mut BoundingBox, point: Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        bbox.0[axis] = bbox.0[axis].min(value);
        bbox.1[axis] = bbox.1[axis].max(value);
    }
}

impl super::PlaterSession {
    /// The instance's `Selection::get_bounding_sphere`, centre and radius. The centre is
    /// `Selection::setup_cache`'s rotation pivot (`Selection.cpp:2548`), about which
    /// `rotate_instance` turns it (`:1391`); the rotate gizmo circles the sphere
    /// (`GLGizmoRotate.cpp:240-242`).
    pub fn bounding_sphere(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<([f64; 3], f64), crate::SliceError> {
        self.check(object, instance)?;
        Ok(bounding_sphere(
            &self.project,
            &BTreeSet::from([(object, instance)]),
        ))
    }
}
