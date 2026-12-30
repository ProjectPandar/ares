//! `PartPlate::check_single_extruder_mixed_filament_risk` (`PartPlate.cpp:3746-3785`).

use crate::Project;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

pub(super) const TEXT: &str = "Printing mixed-color filament on a single-extruder printer requires frequent filament changes and flushing, which may significantly increase waste and the risk of nozzle / waste-chute clogging.";

pub(super) fn check(
    project: &Project,
    full_config: &DynamicPrintConfig,
    project_config: &DynamicPrintConfig,
    objects_on_plate: &[usize],
) -> Option<String> {
    let nozzles = full_config.option("nozzle_diameter");
    if nozzles.floats().len() > 1 {
        return None;
    }
    let mixed = project_config.option("filament_is_mixed");
    let is_mixed = mixed.bools();
    if !is_mixed.iter().any(|&value| value) {
        return None;
    }
    let is_mixed_slot = |filament: i32| {
        u32::try_from(filament - 1)
            .ok()
            .and_then(|slot| is_mixed.get(slot as usize))
            .copied()
            .unwrap_or(false)
    };
    for &index in objects_on_plate {
        let object = &project.objects()[index];
        let object_filament = object.filament().unwrap_or(1);
        if is_mixed_slot(object_filament) {
            return Some(TEXT.to_owned());
        }
        for volume in object.volumes() {
            let volume_filament = volume.filament().unwrap_or(object_filament);
            if is_mixed_slot(volume_filament) {
                return Some(TEXT.to_owned());
            }
        }
    }
    None
}
