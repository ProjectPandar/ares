use crate::{
    GCodeFlavor, ProjectBedType,
    project_slice::{extruders, perimeters::classic::traversal::PreparedPostClassicTraversal},
};

use super::super::temperature::append_logical as append_nozzle_temperature;

// GCode.cpp:6906–6942: parallel heads always receive an explicit heater address.
pub(super) fn append_imex_layer_two(
    output: &mut Vec<u8>,
    settings: &crate::ProjectSettings,
    mode: &super::template::ImexMode,
    printing_filament: Option<usize>,
) {
    let printer = &settings.printer.gcode;
    let map = &printer.physical_extruder_map.0;
    let printing_head = printing_filament.and_then(|slot| mode.physical_head(map, slot));
    let loaded = settings.filament.gcode.filament_diameter.0.len();
    for &head in mode.active_heads() {
        let slot = if Some(head) == printing_head {
            printing_filament
        } else {
            mode.filament_for_head(map, head)
        };
        if let Some(slot) = slot.filter(|&slot| slot < loaded) {
            let temperature = filament_int(
                &settings.filament.print.nozzle_temperature,
                slot,
                "nozzle_temperature",
            );
            if temperature > 0 {
                output.extend_from_slice(
                    super::super::temperature::command(
                        printer.gcode_flavor,
                        temperature as u32,
                        false,
                        Some(head as usize),
                        "set IMEX tool temperature",
                    )
                    .as_bytes(),
                );
            }
        }
    }
}

// GCode.cpp:3994-4003,5497-5513,5525-5530: preserve each reader's filament context.
pub(super) fn first_layer_bed_temperature(
    traversal: &PreparedPostClassicTraversal,
    first_printing_filament: usize,
    first_layer_tools: &[usize],
) -> i32 {
    let settings = &traversal.resolved.views.full;
    use crate::ProjectBedType;
    let filament = &settings.filament.print;
    let temps: &[crate::OrcaInts] = match settings.project.print.curr_bed_type {
        ProjectBedType::DefaultPlate => &[],
        ProjectBedType::SupertackPlate => {
            std::slice::from_ref(&filament.supertack_plate_temp_initial_layer)
        }
        ProjectBedType::CoolPlate => std::slice::from_ref(&filament.cool_plate_temp_initial_layer),
        ProjectBedType::EngineeringPlate => {
            std::slice::from_ref(&filament.eng_plate_temp_initial_layer)
        }
        ProjectBedType::HighTempPlate => {
            std::slice::from_ref(&filament.hot_plate_temp_initial_layer)
        }
        ProjectBedType::TexturedPeiPlate => {
            std::slice::from_ref(&filament.textured_plate_temp_initial_layer)
        }
        ProjectBedType::TexturedCoolPlate => {
            std::slice::from_ref(&filament.textured_cool_plate_temp_initial_layer)
        }
    };
    let temps = temps
        .iter()
        .flat_map(|values| values.0.iter().map(|value| value.0))
        .collect::<Vec<_>>();
    let bed_default = bed_temperature_default(settings.project.print.curr_bed_type, true);
    match settings.printer.gcode.bed_temperature_formula {
        crate::BedTemperatureFormula::FirstFilament => temps
            .get(first_printing_filament)
            .or_else(|| temps.first())
            .copied()
            .unwrap_or(bed_default),
        crate::BedTemperatureFormula::HighestTemp if temps.is_empty() => bed_default,
        crate::BedTemperatureFormula::HighestTemp => first_layer_tools
            .iter()
            .filter_map(|&tool| temps.get(tool).or_else(|| temps.first()))
            .copied()
            .fold(0, i32::max),
    }
}

/// `_print_first_layer_bed_temperature` and
/// `_print_first_layer_extruder_temperatures` (`GCode.cpp:3118-3124`,
/// `GCode.cpp:4023-4087`). Temperatures precede the custom-role tag and are
/// omitted when the rendered machine-start G-code already controls them.
pub(super) fn append_startup(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    machine_start_gcode: &str,
    bed_temperature: i32,
) -> i32 {
    let flavor = traversal.resolved.views.full.printer.gcode.gcode_flavor;
    if flavor == GCodeFlavor::Klipper {
        return 0;
    }

    if bed_temperature != 0 && !sets_temperature(machine_start_gcode, &["M140", "M190"], false) {
        output.extend_from_slice(
            format!(
                "M190 S{bed_temperature} ; set bed temperature and wait for it to be reached\n"
            )
            .as_bytes(),
        );
    }
    let temperature_set_by_start = sets_temperature(
        machine_start_gcode,
        &["M104", "M109"],
        flavor == GCodeFlavor::RepRapFirmware,
    );
    append_nozzle_temperatures(output, traversal, temperature_set_by_start, false);
    bed_temperature
}

pub(super) fn overall_chamber_temperature(
    traversal: &PreparedPostClassicTraversal,
    used_extruders: &[usize],
) -> i32 {
    chamber_settings(traversal, used_extruders).1
}

pub(super) fn append_chamber_shutdown(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    used_extruders: &[usize],
) {
    let (active, temperature) = chamber_settings(traversal, used_extruders);
    if active && temperature > 0 {
        output.extend_from_slice(b"M141 S0;set chamber_temperature\n");
    }
}

pub(super) fn append_chamber_startup(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    machine_start_gcode: &str,
    used_extruders: &[usize],
) {
    let (active, temperature) = chamber_settings(traversal, used_extruders);
    if !active
        || temperature <= 0
        || sets_temperature(machine_start_gcode, &["M141", "M191"], false)
    {
        return;
    }
    let auxiliary_fan = traversal.resolved.views.runtime_gcode.auxiliary_fan.0;
    if auxiliary_fan {
        output.extend_from_slice(b"M106 P2 S255 \n");
    }
    output.extend_from_slice(
        format!("M191 S{temperature} ;set chamber_temperature and wait for it to be reached\n")
            .as_bytes(),
    );
    if auxiliary_fan {
        output.extend_from_slice(b"M106 P2 S0 \n");
    }
}

fn chamber_settings(
    traversal: &PreparedPostClassicTraversal,
    used_extruders: &[usize],
) -> (bool, i32) {
    let filament = &traversal.resolved.views.full.filament.print;
    used_extruders
        .iter()
        .copied()
        .fold((false, 0), |(active, maximum), index| {
            let enabled = filament
                .activate_chamber_temp_control
                .0
                .get(index)
                .or_else(|| filament.activate_chamber_temp_control.0.first())
                .is_some_and(|value| value.0);
            (
                active || enabled,
                maximum.max(filament_int(
                    &filament.chamber_temperature,
                    index,
                    "chamber_temperature",
                )),
            )
        })
}

pub(super) fn registered_int_default(key: &str) -> i32 {
    crate::options::registry::option_definition(key)
        .and_then(|definition| definition.default_value.split(',').next())
        .and_then(|value| value.trim().parse::<i32>().ok())
        .unwrap_or(0)
}

pub(super) fn bed_temperature_default(bed_type: ProjectBedType, initial: bool) -> i32 {
    let key = match (bed_type, initial) {
        (ProjectBedType::DefaultPlate, _) => None,
        (ProjectBedType::SupertackPlate, true) => Some("supertack_plate_temp_initial_layer"),
        (ProjectBedType::SupertackPlate, false) => Some("supertack_plate_temp"),
        (ProjectBedType::CoolPlate, true) => Some("cool_plate_temp_initial_layer"),
        (ProjectBedType::CoolPlate, false) => Some("cool_plate_temp"),
        (ProjectBedType::EngineeringPlate, true) => Some("eng_plate_temp_initial_layer"),
        (ProjectBedType::EngineeringPlate, false) => Some("eng_plate_temp"),
        (ProjectBedType::HighTempPlate, true) => Some("hot_plate_temp_initial_layer"),
        (ProjectBedType::HighTempPlate, false) => Some("hot_plate_temp"),
        (ProjectBedType::TexturedPeiPlate, true) => Some("textured_plate_temp_initial_layer"),
        (ProjectBedType::TexturedPeiPlate, false) => Some("textured_plate_temp"),
        (ProjectBedType::TexturedCoolPlate, true) => Some("textured_cool_plate_temp_initial_layer"),
        (ProjectBedType::TexturedCoolPlate, false) => Some("textured_cool_plate_temp"),
    };
    key.map_or(0, registered_int_default)
}

pub(super) fn filament_int(values: &crate::OrcaInts, index: usize, key: &str) -> i32 {
    if values.0.is_empty() {
        return registered_int_default(key);
    }
    values
        .0
        .get(index)
        .or_else(|| values.0.first())
        .map_or(0, |value| value.0)
}

pub(super) fn append_nozzle_temperatures(
    output: &mut Vec<u8>,
    traversal: &PreparedPostClassicTraversal,
    temperature_set_by_start: bool,
    wait: bool,
) {
    if temperature_set_by_start {
        return;
    }

    let settings = &traversal.resolved.views.full;
    let runtime = &traversal.resolved.views.runtime_gcode;
    let mut used = used_filaments(traversal);
    let single_extruder_multi_material = runtime.single_extruder_multi_material.0;
    if single_extruder_multi_material {
        used.truncate(1);
    }
    let multiple_extruders =
        settings.project.print.nozzle_diameter.0.len() > 1 && !single_extruder_multi_material;
    let first = used[0];
    let ooze_prevention = settings.process.print.ooze_prevention.0;
    for tool in used {
        let mut temperature = filament_int(
            &settings.filament.print.nozzle_temperature_initial_layer,
            tool,
            "nozzle_temperature_initial_layer",
        );
        if ooze_prevention && tool != first {
            let idle = filament_int(
                &settings.filament.print.idle_temperature,
                tool,
                "idle_temperature",
            );
            temperature = if idle == 0 {
                temperature + settings.process.print.standby_temperature_delta.0
            } else {
                idle
            };
        }
        if temperature > 0 {
            append_nozzle_temperature(
                output,
                &settings.printer.gcode,
                temperature as u32,
                wait,
                multiple_extruders.then_some(tool),
            );
        }
    }
}

fn used_filaments(traversal: &PreparedPostClassicTraversal) -> Vec<usize> {
    let mut used = extruders::collect_project_object_extruders(
        traversal.project.objects(),
        &traversal.resolved.objects,
        traversal.resolved.logical_filament_count,
    )
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if used.is_empty() {
        used.push(0);
    }
    used.sort_unstable();
    used.dedup();
    used
}

pub(super) fn sets_temperature(gcode: &str, commands: &[&str], include_g10: bool) -> bool {
    // GCode.cpp:780-840 scans a NUL-terminated string, not whitespace tokens.
    let bytes = gcode.as_bytes();
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let commands = [commands[0], commands[1]].map(|command| command[1..].parse::<i32>().unwrap());
    let mut position = 0;
    let mut temperature_set = false;
    while at(position) != 0 {
        while matches!(at(position), b' ' | b'\t') {
            position += 1;
        }
        if at(position) == b'M' || (include_g10 && at(position) == b'G') {
            let is_gcode = at(position) == b'G';
            position += 1;
            let (number, end) = strtol(bytes, position);
            let number = number as i32;
            // Preserve C++'s (conversion && is_gcode) ? G10 : M-code test.
            let matched = if end != position && is_gcode {
                number == 10
            } else {
                commands.contains(&number)
            };
            if matched {
                position = end;
                temperature_set |= !is_gcode;
                let (end, parameter_sets_temperature) =
                    scan_temperature_parameters(bytes, position);
                position = end;
                temperature_set |= parameter_sets_temperature;
            }
        }
        while !matches!(at(position), b'\r' | b'\n' | 0) {
            position += 1;
        }
        while matches!(at(position), b'\r' | b'\n') {
            position += 1;
        }
    }
    temperature_set
}

// GCode.cpp:561-583, the matched-command parameter loop.
fn scan_temperature_parameters(bytes: &[u8], mut position: usize) -> (usize, bool) {
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let mut temperature_set = false;
    while !matches!(at(position), b';' | b'\r' | b'\n' | 0) {
        while matches!(at(position), b' ' | b'\t') {
            position += 1;
        }
        if at(position) == b'S' {
            position += 1;
            while matches!(at(position), b' ' | b'\t') {
                position += 1;
            }
            let (_, end) = strtol(bytes, position);
            if end > position {
                position = end;
                temperature_set = true;
            }
        } else {
            while !matches!(at(position), b' ' | b'\t' | b';' | b'\r' | b'\n' | 0) {
                position += 1;
            }
        }
    }
    (position, temperature_set)
}

fn strtol(bytes: &[u8], start: usize) -> (i64, usize) {
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let mut end = start;
    while matches!(at(end), b' ' | b'\t' | b'\n' | b'\r' | 11 | 12) {
        end += 1;
    }
    let negative = at(end) == b'-';
    if matches!(at(end), b'+' | b'-') {
        end += 1;
    }
    let digits = end;
    let mut value = 0_i64;
    while at(end).is_ascii_digit() {
        let digit = i64::from(at(end) - b'0');
        value = value.saturating_mul(10);
        value = if negative {
            value.saturating_sub(digit)
        } else {
            value.saturating_add(digit)
        };
        end += 1;
    }
    if end == digits {
        (0, start)
    } else {
        (value, end)
    }
}
