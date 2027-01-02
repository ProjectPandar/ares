//! `PartPlate::check_filament_printable` (`PartPlate.cpp:3702-3733`).

use crate::Project;
use crate::options::ProjectFilamentMapMode;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

pub(super) fn check(
    project: &Project,
    config: &DynamicPrintConfig,
    used: &[i32],
) -> Option<String> {
    let source = project.current_plate_index();
    let (own_mode, own_map) = project.plate_filament_map(source);
    let mode = own_mode.unwrap_or_else(|| {
        if config.option("filament_map_mode").key() == "Manual" {
            ProjectFilamentMapMode::Manual
        } else {
            ProjectFilamentMapMode::AutoForFlush
        }
    });
    if mode != ProjectFilamentMapMode::Manual || used.is_empty() {
        return None;
    }
    let maps: Vec<i32> = if own_map.is_empty() {
        config
            .option("filament_map")
            .ints()
            .iter()
            .map(|&value| value as i32)
            .collect()
    } else {
        own_map
    };
    let types = config.option("filament_type");
    let types = types.strings();
    let printables = config.option("filament_printable");
    let printables = printables.ints();
    let count = types.len().min(printables.len()).min(maps.len());
    for &filament in used {
        let Some(slot) = usize::try_from(filament - 1).ok() else {
            continue;
        };
        if slot >= count {
            continue;
        }
        let extruder = maps[slot] - 1;
        let printable = u32::try_from(extruder)
            .ok()
            .filter(|&bit| bit < 32)
            .is_some_and(|bit| (printables[slot] >> bit) & 1 != 0);
        if !printable {
            let nozzle = if extruder == 0 { "left" } else { "right" };
            return Some(format!("The {nozzle} nozzle cannot print {}.", types[slot]));
        }
    }
    None
}
