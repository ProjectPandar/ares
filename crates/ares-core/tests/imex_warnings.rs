//! Pre-slice IMEX warnings (`Plater.cpp:13650-13785`).
use std::collections::BTreeMap;

use ares_core::{
    OrcaBool, OrcaBools, OrcaFloat, OrcaFloats, OrcaInt, OrcaInts, OrcaString, OrcaStrings,
    ProjectBedType, ProjectSettings, collect_imex_warnings,
};

const BED_55_61: &str = "Bed temperature conflict: T1 (PLA) sets the bed to 55℃ — T2 (PLA) requires 61℃. The primary tool controls the bed; secondary tools print at whatever temperature it sets.";
const MISMATCH_PLA_ABS: &str = "Filament type mismatch: T1 uses PLA and T2 uses ABS. These materials have incompatible requirements and are not designed to print together.";

fn settings(types: &[&str], bed_temps: &[i32]) -> ProjectSettings {
    let mut settings = ProjectSettings::default();
    settings.printer.gcode.is_imex = OrcaBool(true);
    settings.printer.gcode.imex_mode_names = OrcaStrings(
        ["primary", "copy", "mirror"]
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
    );
    settings.printer.gcode.imex_mode_active_tools = OrcaStrings(
        ["0:P", "0:P,1:C", "0:P,1:M"]
            .iter()
            .map(|tools| (*tools).to_owned())
            .collect(),
    );
    settings.printer.gcode.physical_extruder_map =
        OrcaInts((0..types.len() as i32).map(OrcaInt).collect());
    settings.project.print.nozzle_diameter = OrcaFloats(vec![OrcaFloat(0.4); types.len()]);
    settings.project.print.curr_bed_type = ProjectBedType::HighTempPlate;
    settings.filament.gcode.filament_type =
        OrcaStrings(types.iter().map(|name| (*name).to_owned()).collect());
    settings.filament.print.hot_plate_temp =
        OrcaInts(bed_temps.iter().copied().map(OrcaInt).collect());
    settings.process.object.imex_parallel_mode = OrcaString("copy".to_owned());
    settings
}

fn warnings(
    settings: &ProjectSettings,
    mode: &str,
    used_slots_1b: &[i32],
    plate_map: &[(i32, i32)],
) -> Vec<String> {
    let plate_map: BTreeMap<i32, i32> = plate_map.iter().copied().collect();
    collect_imex_warnings(settings, mode, used_slots_1b, &plate_map)
}

#[test]
fn same_types_and_temps_are_silent() {
    let s = settings(&["PLA", "PLA"], &[55, 55]);
    assert_eq!(warnings(&s, "copy", &[1, 2], &[]), Vec::<String>::new());
}

#[test]
fn different_filament_types_report_the_mismatch() {
    let s = settings(&["PLA", "ABS"], &[55, 55]);
    assert_eq!(
        warnings(&s, "copy", &[1, 2], &[]),
        vec![MISMATCH_PLA_ABS.to_owned()]
    );
}

#[test]
fn bed_temperature_conflict_starts_above_five_degrees() {
    let five = settings(&["PLA", "PLA"], &[55, 60]);
    assert_eq!(warnings(&five, "copy", &[1, 2], &[]), Vec::<String>::new());
    let six = settings(&["PLA", "PLA"], &[55, 61]);
    assert_eq!(
        warnings(&six, "copy", &[1, 2], &[]),
        vec![BED_55_61.to_owned()]
    );
}

#[test]
fn both_warnings_keep_the_bed_then_type_order() {
    let s = settings(&["PLA", "ABS"], &[55, 90]);
    assert_eq!(
        warnings(&s, "copy", &[1, 2], &[]),
        vec![
            "Bed temperature conflict: T1 (PLA) sets the bed to 55℃ — T2 (ABS) requires 90℃. The primary tool controls the bed; secondary tools print at whatever temperature it sets.".to_owned(),
            MISMATCH_PLA_ABS.to_owned(),
        ]
    );
}

#[test]
fn secondary_uses_its_own_entry_in_the_head_map() {
    let s = settings(&["PLA", "ABS", "PETG"], &[55, 90, 70]);
    assert_eq!(
        warnings(&s, "copy", &[1, 2], &[(1, 3)]),
        vec![
            "Bed temperature conflict: T1 (PLA) sets the bed to 55℃ — T2 (PETG) requires 70℃. The primary tool controls the bed; secondary tools print at whatever temperature it sets.".to_owned(),
            "Filament type mismatch: T1 uses PLA and T2 uses PETG. These materials have incompatible requirements and are not designed to print together.".to_owned(),
        ]
    );
}

#[test]
fn primary_falls_back_to_the_printers_own_routing() {
    let s = settings(&["PLA", "ABS"], &[55, 90]);
    assert_eq!(
        warnings(&s, "copy", &[2], &[]),
        vec![
            "Bed temperature conflict: T1 (PLA) sets the bed to 55℃ — T2 (ABS) requires 90℃. The primary tool controls the bed; secondary tools print at whatever temperature it sets.".to_owned(),
            MISMATCH_PLA_ABS.to_owned(),
        ]
    );
}

#[test]
fn primary_and_unknown_modes_are_not_parallel() {
    let s = settings(&["PLA", "ABS"], &[55, 90]);
    assert_eq!(warnings(&s, "primary", &[1, 2], &[]), Vec::<String>::new());
    assert_eq!(warnings(&s, "missing", &[1, 2], &[]), Vec::<String>::new());
}

#[test]
fn support_filament_uses_its_displayed_type() {
    let mut s = settings(&["PLA", "PLA"], &[55, 55]);
    s.filament.gcode.filament_is_support = OrcaBools(vec![OrcaBool(false), OrcaBool(true)]);
    assert_eq!(
        warnings(&s, "copy", &[1, 2], &[]),
        vec![
            "Filament type mismatch: T1 uses PLA and T2 uses Sup.PLA. These materials have incompatible requirements and are not designed to print together.".to_owned()
        ]
    );
}
