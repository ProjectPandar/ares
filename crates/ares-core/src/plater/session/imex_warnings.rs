//! Pre-slice IMEX warnings (`Plater.cpp:13650-13785`).

use std::collections::BTreeMap;

use crate::OrcaInt;
use crate::arrangement::imex_zones::{
    IMEX_PRIMARY_MODE, first_filament_for_physical_head, imex_resolve_routing,
    resolve_filament_for_head,
};
use crate::options::{
    ProjectBedType, ProjectSettings, effective_physical_extruder_map,
    filament_type_display_for_settings,
};

/// `MAXIMUM_EXTRUDER_NUMBER` (`libslic3r.h:70`).
const MAXIMUM_EXTRUDER_NUMBER: usize = 64;

fn bed_temps(settings: &ProjectSettings) -> Option<&[OrcaInt]> {
    let print = &settings.filament.print;
    match settings.project.print.curr_bed_type {
        ProjectBedType::SupertackPlate => Some(&print.supertack_plate_temp.0),
        ProjectBedType::CoolPlate => Some(&print.cool_plate_temp.0),
        ProjectBedType::TexturedCoolPlate => Some(&print.textured_cool_plate_temp.0),
        ProjectBedType::EngineeringPlate => Some(&print.eng_plate_temp.0),
        ProjectBedType::HighTempPlate => Some(&print.hot_plate_temp.0),
        ProjectBedType::TexturedPeiPlate => Some(&print.textured_plate_temp.0),
        ProjectBedType::DefaultPlate => None,
    }
}

fn filament_type(settings: &ProjectSettings, logical: Option<usize>) -> String {
    logical
        .map(|index| filament_type_display_for_settings(settings, index))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// `collect_imex_warnings` (`Plater.cpp:13650-13785`): the warning lines of one plate.
///
/// `used_slots_1b` are the plate's 1-based filaments (`PartPlate::get_extruders(true)`), and
/// `plate_head_map` is its own `imex_head_filament_map` (1-based slots, as parsed by
/// `parse_imex_head_filament_map`). The effective mode is resolved by the caller the same way
/// `PartPlate::get_effective_imex_mode` does.
pub fn collect_imex_warnings(
    settings: &ProjectSettings,
    mode: &str,
    used_slots_1b: &[i32],
    plate_head_map: &BTreeMap<i32, i32>,
) -> Vec<String> {
    let mut warnings = Vec::new();
    if mode.is_empty() || mode == IMEX_PRIMARY_MODE {
        return warnings;
    }
    let printer = &settings.printer.gcode;
    let pem = effective_physical_extruder_map(
        Some(&printer.physical_extruder_map),
        settings.project.print.nozzle_diameter.0.len(),
    );
    let routing = imex_resolve_routing(printer, mode, used_slots_1b, &pem.0);
    let primary_tool = routing.primary_phys;
    let max_tool = settings
        .filament
        .gcode
        .filament_type
        .0
        .len()
        .min(MAXIMUM_EXTRUDER_NUMBER);
    let active_tools: Vec<i32> = routing
        .tools
        .iter()
        .map(|&(phys, _)| phys)
        .filter(|&phys| max_tool == 0 || (phys as usize) < max_tool)
        .collect();
    if active_tools.len() < 2 || primary_tool < 0 {
        return warnings;
    }

    let primary_logical = (routing.primary_logical >= 0)
        .then_some(routing.primary_logical as usize)
        .or_else(|| first_filament_for_physical_head(&pem.0, primary_tool));
    let bed_temps = bed_temps(settings);
    let primary_bed_temp = bed_temps
        .and_then(|temps| primary_logical.and_then(|logical| temps.get(logical)))
        .map_or(0, |temp| temp.0);
    let primary_type = filament_type(settings, primary_logical);

    for tool in active_tools {
        if tool == primary_tool {
            continue;
        }
        let secondary_logical = resolve_filament_for_head(plate_head_map, &pem.0, tool)
            .or_else(|| usize::try_from(tool).ok());
        let secondary_type = filament_type(settings, secondary_logical);
        if let (Some(temps), true) = (bed_temps, primary_bed_temp > 0)
            && let Some(logical) = secondary_logical
            && logical < temps.len()
        {
            let secondary_bed_temp = temps[logical].0;
            if secondary_bed_temp > 0 && (secondary_bed_temp - primary_bed_temp).abs() > 5 {
                warnings.push(format!(
                    "Bed temperature conflict: T{} ({}) sets the bed to {}℃ — T{} ({}) requires {}℃. The primary tool controls the bed; secondary tools print at whatever temperature it sets.",
                    primary_tool + 1,
                    primary_type,
                    primary_bed_temp,
                    tool + 1,
                    secondary_type,
                    secondary_bed_temp
                ));
            }
        }
        if primary_type != secondary_type
            && primary_type != "unknown"
            && secondary_type != "unknown"
        {
            warnings.push(format!(
                "Filament type mismatch: T{} uses {} and T{} uses {}. These materials have incompatible requirements and are not designed to print together.",
                primary_tool + 1,
                primary_type,
                tool + 1,
                secondary_type
            ));
        }
    }
    warnings
}
