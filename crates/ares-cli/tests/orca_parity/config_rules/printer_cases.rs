use std::collections::BTreeMap;

use ares_core::OptionMode;
use ares_core::config_rules::ConfigRuleFacts;

use super::cases::{Case, CaseCall, context};

fn config(entries: &[(&'static str, &'static str)]) -> BTreeMap<&'static str, String> {
    entries
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect()
}

fn facts() -> ConfigRuleFacts {
    let mut facts = context(0);
    facts.is_bbl_printer = false;
    facts.mode = OptionMode::Expert;
    facts.variant_index = 0;
    facts.printer.nozzle_diameter = vec![0.4];
    facts.printer.support_wrapping_detection = true;
    facts
}

fn toggle(
    label: &str,
    page: &'static str,
    entries: &[(&'static str, &'static str)],
    mut base: ConfigRuleFacts,
    answers: &[&'static str],
) -> Case {
    base.printer.nozzle_diameter = vec![0.4];
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts: base,
        call: CaseCall::PrinterToggle {
            page,
            answers: answers.to_vec(),
            checkboxes: Vec::new(),
        },
    }
}

fn change(
    label: &str,
    page: &'static str,
    opt_key: &'static str,
    value: &'static str,
    entries: &[(&'static str, &'static str)],
    mut base: ConfigRuleFacts,
    auto_calculate_flush: bool,
    answers: &[&'static str],
) -> Case {
    base.printer.nozzle_diameter = vec![0.4];
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts: base,
        call: CaseCall::PrinterChange {
            page,
            opt_key,
            value,
            auto_calculate_flush,
            active_extruder: 0,
            answers: answers.to_vec(),
            checkboxes: Vec::new(),
        },
    }
}

pub fn toggle_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for page in [
        "basic_information",
        "machine_gcode",
        "multimaterial",
        "extruder",
        "motion_ability",
    ] {
        cases.push(toggle(
            &format!("printer toggle default {page}"),
            page,
            &[],
            facts(),
            &[],
        ));
    }
    cases.push(toggle(
        "basic belt expert",
        "basic_information",
        &[
            ("belt_printer", "1"),
            ("belt_slice_rotation", "x"),
            ("support_parallel_printheads", "1"),
            ("bed_exclude_volume_mode", "per_extruder"),
        ],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "basic cool filter multi extruder",
        "basic_information",
        &[("support_cooling_filter", "1")],
        {
            let mut f = facts();
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        &[],
    ));
    cases.push(toggle(
        "machine gcode wrapping unsupported",
        "machine_gcode",
        &[],
        {
            let mut f = facts();
            f.printer.support_wrapping_detection = false;
            f
        },
        &[],
    ));
    cases.push(toggle(
        "multimaterial bbl type2 semm",
        "multimaterial",
        &[
            ("wipe_tower_type", "type2"),
            ("single_extruder_multi_material", "1"),
        ],
        {
            let mut f = facts();
            f.is_bbl_printer = true;
            f
        },
        &[],
    ));
    cases.push(toggle(
        "multimaterial manual reset",
        "multimaterial",
        &[("manual_filament_change", "1")],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "multimaterial imex normalize",
        "multimaterial",
        &[
            ("is_imex", "1"),
            ("imex_gantry_count", "1"),
            ("imex_tools_per_gantry", "2"),
            ("imex_tool_layout", "rear-left"),
        ],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "extruder firmware wipe yes",
        "extruder",
        &[
            ("use_firmware_retraction", "1"),
            ("wipe", "1"),
            ("retraction_length", "0.8"),
            ("retract_before_wipe", "50"),
        ],
        facts(),
        &["yes"],
    ));
    cases.push(toggle(
        "extruder firmware wipe no",
        "extruder",
        &[
            ("use_firmware_retraction", "1"),
            ("wipe", "1"),
            ("retraction_length", "0.8"),
            ("retract_before_wipe", "50"),
        ],
        facts(),
        &["no"],
    ));
    cases.push(toggle(
        "extruder firmware wipe default answer",
        "extruder",
        &[
            ("use_firmware_retraction", "1"),
            ("wipe", "1"),
            ("retraction_length", "0.8"),
            ("retract_before_wipe", "50"),
        ],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "extruder no retraction long cut",
        "extruder",
        &[
            ("use_firmware_retraction", "0"),
            ("wipe", "0"),
            ("retraction_length", "0"),
            ("long_retractions_when_cut", "1"),
            ("enable_long_retraction_when_cut", "2"),
            ("z_hop_types", "Spiral Lift"),
        ],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "extruder two extruders wiping",
        "extruder",
        &[
            ("use_firmware_retraction", "0"),
            ("wipe", "1"),
            ("retraction_length", "0.8"),
            ("retract_before_wipe", "100"),
            ("retract_after_wipe", "50"),
            ("retract_length_toolchange", "0.5"),
        ],
        {
            let mut f = facts();
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        &[],
    ));
    cases.push(toggle(
        "motion klipper input shaper reset",
        "motion_ability",
        &[
            ("gcode_flavor", "klipper"),
            ("input_shaping_type", "ZVDD"),
            ("machine_max_junction_deviation", "0"),
            ("machine_max_jerk_x", "5"),
            ("input_shaping_emit", "1"),
            ("emit_machine_limits_to_gcode", "1"),
        ],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "motion marlin2 input shaping",
        "motion_ability",
        &[
            ("gcode_flavor", "marlin2"),
            ("input_shaping_type", "ZV"),
            ("machine_max_junction_deviation", "0.1"),
            ("resonance_avoidance", "1"),
            ("emit_machine_limits_to_gcode", "1"),
            ("input_shaping_emit", "1"),
        ],
        facts(),
        &[],
    ));
    cases.push(toggle(
        "motion reprapfirmware input shaping",
        "motion_ability",
        &[
            ("gcode_flavor", "reprapfirmware"),
            ("input_shaping_type", "ZVD"),
            ("machine_max_junction_deviation", "0"),
            ("emit_machine_limits_to_gcode", "1"),
            ("input_shaping_emit", "1"),
        ],
        facts(),
        &[],
    ));
    cases
}

pub fn change_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    cases.push(change(
        "change retract after wipe sum clamp",
        "extruder",
        "retract_after_wipe#0",
        "70",
        &[("retract_before_wipe", "50"), ("retract_after_wipe", "70")],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change retract after wipe keeps out of range before",
        "extruder",
        "retract_after_wipe#0",
        "40",
        &[("retract_before_wipe", "-5"), ("retract_after_wipe", "40")],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change retract before wipe clamp",
        "extruder",
        "retract_before_wipe#0",
        "150",
        &[("retract_before_wipe", "50"), ("retract_after_wipe", "90")],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change long retractions warning",
        "extruder",
        "long_retractions_when_cut#0",
        "1",
        &[("long_retractions_when_cut", "1")],
        facts(),
        true,
        &["ok"],
    ));
    cases.push(change(
        "change semm false purges reset",
        "multimaterial",
        "single_extruder_multi_material",
        "0",
        &[
            ("single_extruder_multi_material", "0"),
            ("purge_in_prime_tower", "1"),
        ],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change bbl min layer height propagates",
        "extruder",
        "min_layer_height#0",
        "0.15",
        &[
            ("min_layer_height", "0.1,0.2"),
            ("nozzle_diameter", "0.4,0.4"),
        ],
        {
            let mut f = facts();
            f.is_bbl_printer = true;
            f
        },
        false,
        &[],
    ));
    cases.push(change(
        "change gcode flavor resets shaper",
        "motion_ability",
        "gcode_flavor",
        "klipper",
        &[("gcode_flavor", "klipper"), ("input_shaping_type", "ZVDD")],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change per extruder shared copy",
        "basic_information",
        "bed_exclude_volume_mode",
        "per_extruder",
        &[
            ("bed_exclude_volume_mode", "per_extruder"),
            ("bed_exclude_volumes", "10x20"),
            ("extruder_bed_exclude_volumes", ""),
            ("nozzle_diameter", "0.4,0.4"),
        ],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change pellet diameter conversion",
        "basic_information",
        "pellet_flow_coefficient",
        "0.5",
        &[("pellet_flow_coefficient", "0.5")],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change filament diameter conversion",
        "basic_information",
        "filament_diameter",
        "1.75",
        &[("filament_diameter", "1.75")],
        facts(),
        false,
        &[],
    ));
    cases.push(change(
        "change shared prime tower disable",
        "extruder",
        "enable_prime_tower",
        "0",
        &[
            ("enable_prime_tower", "0"),
            ("timelapse_type", "1"),
            ("enable_wrapping_detection", "0"),
        ],
        facts(),
        false,
        &[],
    ));
    cases
}
