//! Member merging, brim conversion and assembly geometry helpers for `assemble.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::options::{
    ObjectOptionOverrides, RegionOptionOverrides, deserialize_object_model_field,
};
use crate::{Point3d, SliceError, Transform3d};

use super::super::{PreciseSeamType, ProjectObject, ProjectVolume, ProjectVolumeType};
use super::{Member, OrderPlan};

pub(super) struct MergedMembers {
    pub(super) volumes: Vec<ProjectVolume>,
    pub(super) object_overrides: ObjectOptionOverrides,
    pub(super) region_overrides: RegionOptionOverrides,
    pub(super) config_edits: BTreeMap<String, Option<String>>,
    pub(super) layer_ranges: Vec<crate::project::layer_config_ranges::LayerConfigRange>,
    pub(super) brim_points: Vec<crate::project::brim_ear_points::BrimPoint>,
}

pub(super) fn merge_members(members: &[Member]) -> Result<MergedMembers, SliceError> {
    let mut merged = MergedMembers {
        volumes: Vec::new(),
        object_overrides: ObjectOptionOverrides::default(),
        region_overrides: RegionOptionOverrides::default(),
        config_edits: BTreeMap::new(),
        layer_ranges: Vec::new(),
        brim_points: Vec::new(),
    };
    for member in members {
        merged.volumes.extend(member.volumes.iter().cloned());
        merged.volumes.sort_by_key(volume_sort_key);
        if let Some(extruder) = member.single_volume_extruder
            && let Some(back) = merged.volumes.last_mut()
        {
            back.region_overrides.extruder = Some(extruder);
        }
        merge_config(
            &mut merged.config_edits,
            &mut merged.object_overrides,
            &mut merged.region_overrides,
            &member.metadata,
        )?;
        merge_layer_ranges(&mut merged.layer_ranges, &member.layer_ranges);
        for point in &member.brim_points {
            merged
                .brim_points
                .push(transform_brim_point(member.instance_transform, point));
        }
    }
    Ok(merged)
}

fn merge_config(
    config: &mut BTreeMap<String, Option<String>>,
    object: &mut ObjectOptionOverrides,
    region: &mut RegionOptionOverrides,
    metadata: &[(String, String)],
) -> Result<(), SliceError> {
    for (key, value) in metadata {
        if config.contains_key(key) {
            continue;
        }
        add_config_key(config, object, region, key, value)?;
    }
    Ok(())
}

fn add_config_key(
    config: &mut BTreeMap<String, Option<String>>,
    object: &mut ObjectOptionOverrides,
    region: &mut RegionOptionOverrides,
    key: &str,
    value: &str,
) -> Result<(), SliceError> {
    if let Some((key, value)) =
        deserialize_object_model_field(key.to_owned(), value.to_owned(), object, region, None)?
    {
        config.insert(key, Some(value));
    }
    Ok(())
}

fn merge_layer_ranges(
    target: &mut Vec<crate::project::layer_config_ranges::LayerConfigRange>,
    source: &[crate::project::layer_config_ranges::LayerConfigRange],
) {
    for range in source {
        let exists = target
            .iter()
            .any(|item| item.min_z() == range.min_z() && item.max_z() == range.max_z());
        if !exists {
            target.push(range.clone());
            target.sort_by(|left, right| {
                left.min_z()
                    .total_cmp(&right.min_z())
                    .then_with(|| left.max_z().total_cmp(&right.max_z()))
            });
        }
    }
}

fn transform_brim_point(
    transform: Transform3d,
    point: &crate::project::brim_ear_points::BrimPoint,
) -> crate::project::brim_ear_points::BrimPoint {
    let world = transform.transform_point(Point3d::new(
        f64::from(point.position[0]),
        f64::from(point.position[1]),
        f64::from(point.position[2]),
    ));
    crate::project::brim_ear_points::BrimPoint {
        position: [world.x as f32, world.y as f32, world.z as f32],
        head_front_radius: point.head_front_radius,
    }
}

pub(super) fn local_brim_points(
    points: Vec<crate::project::brim_ear_points::BrimPoint>,
    transform: Transform3d,
) -> Vec<crate::project::brim_ear_points::BrimPoint> {
    let inverse = transform
        .try_inverse_affine()
        .unwrap_or(Transform3d::IDENTITY);
    points
        .into_iter()
        .map(|mut point| {
            let local = inverse.transform_point(Point3d::new(
                f64::from(point.position[0]),
                f64::from(point.position[1]),
                f64::from(point.position[2]),
            ));
            point.position = [local.x as f32, local.y as f32, local.z as f32];
            point
        })
        .collect()
}

pub(super) fn select_object_row(
    grouped: &mut BTreeMap<usize, BTreeSet<usize>>,
    object: usize,
    count: usize,
) {
    let entry = grouped.entry(object).or_default();
    if count > 1 {
        entry.extend(0..count);
    }
}

pub(super) fn append_split_members(
    object: usize,
    selected: &BTreeSet<usize>,
    count: usize,
    added: &mut Vec<(usize, usize)>,
) {
    if selected.is_empty() {
        return;
    }
    let ordered = selected.iter().copied().collect::<Vec<_>>();
    if selected.len() == count {
        for &instance in ordered[1..].iter().rev() {
            added.push((object, instance));
        }
        return;
    }
    added.push((object, ordered[0]));
    if ordered.len() > 1 {
        for &instance in ordered[1..].iter().rev() {
            added.push((object, instance));
        }
    }
}

pub(super) fn remove_partial_instances(object: &mut ProjectObject, selected: &BTreeSet<usize>) {
    for &instance in selected.iter().rev() {
        let removed = object.instances.remove(instance);
        object
            .import_instances
            .retain(|item| item.instance_id() != removed.instance_id());
    }
}

pub(in crate::project) fn volume_bounds(
    volumes: &[ProjectVolume],
    model_parts_only: bool,
) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for volume in volumes
        .iter()
        .filter(|volume| !model_parts_only || volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let matrix = volume.transform();
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            merge_bounds(&mut min, &mut max, point);
        }
    }
    (min, max)
}

/// `ModelObject::min_z()` / `ensure_on_bed`: model parts only.
pub(in crate::project) fn assembly_bounds(volumes: &[ProjectVolume]) -> ([f64; 3], [f64; 3]) {
    volume_bounds(volumes, true)
}

/// `ModelObject::full_raw_mesh_bounding_box()`: every volume, modifiers included.
pub(in crate::project) fn assembly_full_bounds(volumes: &[ProjectVolume]) -> ([f64; 3], [f64; 3]) {
    volume_bounds(volumes, false)
}

fn merge_bounds(min: &mut [f64; 3], max: &mut [f64; 3], point: Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        min[axis] = min[axis].min(value);
        max[axis] = max[axis].max(value);
    }
}

pub(in crate::project) fn assembly_center(min: [f64; 3], max: [f64; 3]) -> [f64; 3] {
    if min[0].is_finite() {
        std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis]))
    } else {
        [0.0; 3]
    }
}

pub(super) fn shift_volumes(volumes: &mut [ProjectVolume], center: [f64; 3]) {
    for volume in volumes {
        volume.transform = volume
            .transform
            .pretranslated(Point3d::new(-center[0], -center[1], -center[2]));
    }
}

pub(super) fn assign_volume_ids(volumes: &mut [ProjectVolume], first: u32) {
    for (index, volume) in volumes.iter_mut().enumerate() {
        volume.id = first.saturating_add(index as u32);
        volume.reset_live_mesh_preparation();
    }
}

pub(in crate::project) fn volume_sort_key(volume: &ProjectVolume) -> u8 {
    if let Some(seam) = volume.precise_seam() {
        return match seam {
            PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right => 6,
            PreciseSeamType::Enforced | PreciseSeamType::Blocked | PreciseSeamType::Neutral => 9,
        };
    }
    match volume.volume_type() {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    }
}

pub(super) fn whole_object_plan(objects: &[usize], plan: &mut OrderPlan) {
    let mut ordered = objects.to_vec();
    ordered.sort_unstable();
    let mut seen = BTreeSet::new();
    for object in ordered {
        if !seen.insert(object) {
            continue;
        }
        plan.removed_whole.push(object);
        plan.members.push((object, 0));
    }
}
