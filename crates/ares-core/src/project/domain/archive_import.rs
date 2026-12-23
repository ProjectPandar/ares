//! `bbs_3mf.cpp` unversioned instance splitting; `Model.cpp:626–655` copy defaults.

use std::collections::BTreeMap;

use super::{ProjectModel, ProjectObject};
use crate::{OrcaInt, options::RegionOptionOverrides};

pub(crate) fn finish_bambu_import(
    models: &mut [ProjectModel],
    objects: &mut Vec<ProjectObject>,
    split: Option<(&str, &BTreeMap<u32, String>)>,
    max_filament_id: i32,
) {
    for object in objects.iter_mut() {
        object.region_overrides.extruder.get_or_insert(OrcaInt(1));
    }
    if let Some((stem, xml_names)) = split {
        split_third_party_copies(models, objects, stem, xml_names);
    }
    for object in objects.iter_mut() {
        object.import_instances = object.instances.clone();
    }
    normalize_extruders(objects, max_filament_id);
}

// bbs_3mf.cpp:2377–2400: a single volume inherits the object extruder.
fn normalize_extruders(objects: &mut [ProjectObject], max_filament_id: i32) {
    for object in objects {
        let extruder = object.region_overrides.extruder.as_mut().unwrap();
        if extruder.0 == 0 || extruder.0 > max_filament_id {
            *extruder = OrcaInt(1);
        }
        if let [volume] = object.volumes.as_mut_slice() {
            volume.region_overrides.extruder = None;
            continue;
        }
        for volume in &mut object.volumes {
            normalize_volume_extruder(&mut volume.region_overrides.extruder, max_filament_id);
        }
    }
}

fn normalize_volume_extruder(extruder: &mut Option<OrcaInt>, max: i32) {
    match extruder {
        Some(OrcaInt(0)) => *extruder = None,
        Some(OrcaInt(value)) if *value > max => *value = 1,
        _ => {}
    }
}

pub(crate) fn split_third_party_copies(
    models: &mut [ProjectModel],
    objects: &mut Vec<ProjectObject>,
    stem: &str,
    xml_names: &BTreeMap<u32, String>,
) {
    if !objects.iter().any(|object| object.instances.len() > 1) {
        return;
    }
    let single_root = objects.len() == 1;
    let mut source_ids: Vec<u32> = objects.iter().map(|object| object.id).collect();
    source_ids.sort_unstable();
    let mut next_id = source_ids
        .iter()
        .max()
        .copied()
        .unwrap_or_default()
        .saturating_add(1);
    let mut copies = Vec::new();
    for source_id in source_ids {
        let Some(position) = objects.iter().position(|object| object.id == source_id) else {
            continue;
        };
        let name = if single_root {
            stem.to_owned()
        } else {
            xml_names.get(&source_id).cloned().unwrap_or_default()
        };
        while objects[position].instances.len() > 1 {
            let instance = objects[position].instances.pop().unwrap();
            let mut copied = objects[position].clone();
            copied.id = next_id;
            copied.name.clone_from(&name);
            copied.object_overrides = Default::default();
            copied.region_overrides = RegionOptionOverrides {
                extruder: Some(OrcaInt(1)),
                ..Default::default()
            };
            copied.instances = vec![instance];
            copied.import_instances = copied.instances.clone();
            for volume in &mut copied.volumes {
                volume.name.clone_from(&copied.name);
                volume.region_overrides = Default::default();
            }
            copies.push((source_id, next_id, copied));
            next_id = next_id.saturating_add(1);
        }
    }
    for (source_id, new_id, copy) in copies {
        objects.push(copy);
        for model in models.iter_mut() {
            if let Some(position) = model.object_ids.iter().position(|id| *id == source_id) {
                model.object_ids.insert(position + 1, new_id);
            }
        }
    }
}
