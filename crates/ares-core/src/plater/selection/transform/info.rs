//! Selection classification (`Selection::update_type`) and key helpers for the one selection
//! transform entry point (`transform.rs`).

use std::collections::{BTreeMap, BTreeSet};

use super::SelectionKey;
use crate::plater::plate_list::InstanceKey;
use crate::{Project, ProjectVolumeType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::plater::selection) enum SelectionKind {
    SingleModifier,
    MultipleModifier,
    SingleVolume,
    MultipleVolume,
    SingleFullObject,
    MultipleFullObject,
    SingleFullInstance,
    MultipleFullInstance,
    Mixed,
}

impl SelectionKind {
    pub(super) fn any_volume(self) -> bool {
        matches!(self, Self::SingleVolume | Self::MultipleVolume)
    }
}

pub(in crate::plater::selection) struct SelectionInfo {
    pub(in crate::plater::selection) kind: SelectionKind,
    pub(in crate::plater::selection) single_full_instance: bool,
}

pub(super) fn selection_info(project: &Project, keys: &[SelectionKey]) -> SelectionInfo {
    let kind = classify(project, keys);
    let first = keys[0];
    let object = &project.objects()[first.object];
    let volumes: BTreeSet<usize> = keys
        .iter()
        .filter(|k| k.object == first.object && k.instance == first.instance)
        .map(|k| k.volume)
        .collect();
    let single_full_instance = keys
        .iter()
        .all(|k| k.object == first.object && k.instance == first.instance)
        && volumes.len() == object.volumes().len();
    SelectionInfo {
        kind,
        single_full_instance,
    }
}

fn is_modifier(project: &Project, key: &SelectionKey) -> bool {
    project.objects()[key.object].volumes()[key.volume].volume_type()
        != ProjectVolumeType::ModelPart
}

fn classify(project: &Project, keys: &[SelectionKey]) -> SelectionKind {
    if keys.len() == 1 {
        let key = keys[0];
        let object = &project.objects()[key.object];
        if is_modifier(project, &key) {
            return SelectionKind::SingleModifier;
        }
        if object.volumes().len() * object.instances().len() == 1 {
            return SelectionKind::SingleFullObject;
        }
        if object.volumes().len() == 1 {
            return SelectionKind::SingleFullInstance;
        }
        return SelectionKind::SingleVolume;
    }
    let mut by_object: BTreeMap<usize, Vec<SelectionKey>> = BTreeMap::new();
    for &key in keys {
        by_object.entry(key.object).or_default().push(key);
    }
    if by_object.len() == 1 {
        let (&object_index, group) = by_object.iter().next().expect("one object");
        return classify_one_object(project, object_index, group);
    }
    let total: usize = by_object
        .keys()
        .map(|&index| {
            let object = &project.objects()[index];
            object.volumes().len() * object.instances().len()
        })
        .sum();
    if total == keys.len() {
        SelectionKind::MultipleFullObject
    } else {
        SelectionKind::Mixed
    }
}

fn classify_one_object(
    project: &Project,
    object_index: usize,
    group: &[SelectionKey],
) -> SelectionKind {
    let object = &project.objects()[object_index];
    let instances: BTreeSet<usize> = group.iter().map(|k| k.instance).collect();
    if object.volumes().len() * object.instances().len() == group.len() {
        return SelectionKind::SingleFullObject;
    }
    if instances.len() > 1 {
        return if instances.len() * object.volumes().len() == group.len() {
            SelectionKind::MultipleFullInstance
        } else {
            SelectionKind::Mixed
        };
    }
    if object.volumes().len() == group.len() {
        return SelectionKind::SingleFullInstance;
    }
    let modifiers = group.iter().filter(|key| is_modifier(project, key)).count();
    match modifiers {
        0 => SelectionKind::MultipleVolume,
        count if count == group.len() => SelectionKind::MultipleModifier,
        _ => SelectionKind::Mixed,
    }
}

pub(super) fn instance_keys(project: &Project) -> Vec<InstanceKey> {
    project
        .objects()
        .iter()
        .enumerate()
        .flat_map(|(object, item)| {
            (0..item.instances().len()).map(move |instance| (object, instance))
        })
        .collect()
}

pub(super) fn selected_instances(keys: &[SelectionKey]) -> BTreeSet<InstanceKey> {
    keys.iter().map(|key| key.instance_key()).collect()
}

pub(super) fn selected_objects(keys: &[SelectionKey]) -> BTreeSet<usize> {
    keys.iter().map(|key| key.object).collect()
}

/// Every volume of the given instances in the selection key order (object, part, instance).
pub(crate) fn selection_keys_of_instances(
    project: &Project,
    instances: &[InstanceKey],
) -> Vec<SelectionKey> {
    let mut keys = BTreeSet::new();
    for &(object, instance) in instances {
        let Some(item) = project.objects().get(object) else {
            continue;
        };
        for volume in 0..item.volumes().len() {
            keys.insert(SelectionKey {
                object,
                volume,
                instance,
            });
        }
    }
    keys.into_iter().collect()
}
