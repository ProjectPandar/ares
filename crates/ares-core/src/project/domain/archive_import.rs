//! `bbs_3mf.cpp` unversioned instance splitting; `Model.cpp:626–655` copy defaults.

use super::ProjectObject;
use crate::{OrcaInt, options::RegionOptionOverrides};

pub(crate) fn finish_bambu_import(
    objects: &mut Vec<ProjectObject>,
    version: u32,
    source_name: impl Fn(&ProjectObject) -> String,
    max_filament_id: i32,
) {
    let mut copies = Vec::new();
    for object in objects.iter_mut() {
        object.region_overrides.extruder.get_or_insert(OrcaInt(1));
        if version != 0 {
            continue;
        }
        while object.instances.len() > 1 {
            let instance = object.instances.pop().unwrap();
            let mut copied = object.clone();
            copied.name = source_name(object);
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
            copies.push(copied);
        }
        object.import_instances = object.instances.clone();
    }
    objects.extend(copies);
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
