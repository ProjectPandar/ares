//! `bbs_3mf.cpp:2376–2402` object and volume extruder defaults.

use super::ProjectObject;
use crate::OrcaInt;

pub(crate) fn finish_bambu_import(objects: &mut [ProjectObject], max_filament_id: i32) {
    for object in objects.iter_mut() {
        object.region_overrides.extruder.get_or_insert(OrcaInt(1));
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
