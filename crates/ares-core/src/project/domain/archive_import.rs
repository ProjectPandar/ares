//! `bbs_3mf.cpp` unversioned instance splitting; `Model.cpp:626–655` copy defaults.

use std::collections::BTreeMap;

use super::{ProjectModel, ProjectObject, instance_split::split_third_party_copies};
use crate::OrcaInt;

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
        let _ = split_third_party_copies(models, objects, stem, xml_names);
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
