//! `PartPlate::check_mixture_of_pla_and_petg` (`PartPlate.cpp:3787-3845`).

use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

pub(super) const TEXT: &str = "PLA and PETG filaments detected in the mixture. Adjust parameters according to the Wiki to ensure print quality.";

pub(super) fn check(config: &DynamicPrintConfig, used: &[i32]) -> Option<String> {
    let types = config.option("filament_type");
    let types = types.strings();
    let mut has_pla = false;
    let mut has_petg = false;
    for &filament in used {
        let Some(slot) = usize::try_from(filament - 1).ok() else {
            continue;
        };
        let Some(kind) = types.get(slot) else {
            continue;
        };
        has_pla |= kind == "PLA";
        has_petg |= kind == "PETG";
    }
    if !has_pla || !has_petg {
        return None;
    }
    // A toolchanger keeps each slot on a separate physical nozzle; upstream compares per slot
    // and a single slot cannot be both PLA and PETG.
    if config.option("machine_tool_change_time").float() > 0.0 {
        return None;
    }
    Some(TEXT.to_owned())
}
