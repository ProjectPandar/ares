use std::collections::BTreeMap;

use ares_core::ProjectBedType;
use ares_core::WipeTowerType;
use ares_core::config_rules::{ConfigRuleFacts, FilamentRuleFacts, FilamentRulePage};

use super::cases::{Case, CaseCall, context};

fn facts(page: FilamentRulePage) -> ConfigRuleFacts {
    let mut facts = context(0);
    facts.filament_page = page;
    facts.project_bed_type = Some(ProjectBedType::CoolPlate);
    facts.is_bbl_printer = false;
    facts.filaments = vec![FilamentRuleFacts {
        filament_type: "PLA".to_owned(),
        ..FilamentRuleFacts::default()
    }];
    facts
}

fn config(entries: &[(&'static str, &'static str)]) -> BTreeMap<&'static str, String> {
    entries
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect()
}

fn case(
    label: &str,
    entries: &[(&'static str, &'static str)],
    facts: ConfigRuleFacts,
    call: CaseCall,
) -> Case {
    Case {
        label: label.to_owned(),
        config: config(entries),
        facts,
        call,
    }
}

fn toggle() -> CaseCall {
    CaseCall::FilamentToggle
}
fn update(answers: &[&'static str]) -> CaseCall {
    CaseCall::FilamentUpdate {
        answers: answers.to_vec(),
        checkboxes: Vec::new(),
    }
}
fn change(opt_key: &'static str, value: &'static str, answers: &[&'static str]) -> CaseCall {
    CaseCall::FilamentChange {
        opt_key,
        value,
        answers: answers.to_vec(),
        checkboxes: Vec::new(),
    }
}

pub fn targeted_cases() -> Vec<Case> {
    let mut cases = Vec::new();

    // Cooling page toggles and the silent initial_layer_fan_speed reset.
    cases.push(case(
        "cooling default",
        &[],
        facts(FilamentRulePage::Cooling),
        toggle(),
    ));
    cases.push(case(
        "cooling enabled branches",
        &[
            ("enable_overhang_bridge_fan", "1"),
            ("slow_down_for_layer_cooling", "1"),
            ("activate_air_filtration", "1"),
            ("activate_air_filtration_during_print", "1"),
            ("activate_air_filtration_on_completion", "0"),
        ],
        {
            let mut f = facts(FilamentRulePage::Cooling);
            f.printer.auxiliary_fan = true;
            f.printer.support_air_filtration = true;
            f
        },
        toggle(),
    ));
    cases.push(case(
        "cooling resets first layer fan",
        &[
            ("close_fan_the_first_x_layers", "2"),
            ("initial_layer_fan_speed", "0,-1"),
        ],
        facts(FilamentRulePage::Cooling),
        toggle(),
    ));

    // Filament page visibility and pressure advance / bed / pellet / chamber branches.
    cases.push(case(
        "filament page cool plate",
        &[],
        facts(FilamentRulePage::Filament),
        toggle(),
    ));
    cases.push(case(
        "filament page bbl multi bed",
        &[
            ("enable_pressure_advance", "1"),
            ("adaptive_pressure_advance", "1"),
            ("volumetric_speed_coefficients", "1 2 3 4 5 6"),
        ],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.is_bbl_printer = true;
            f.printer.support_multi_bed_types = true;
            f.printer.pellet_modded_printer = true;
            f.printer.support_chamber_temp_control = false;
            f
        },
        toggle(),
    ));
    cases.push(case(
        "filament page all bed types",
        &[("volumetric_speed_coefficients", "0 0 0 0 0 0")],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.project_bed_type = Some(ProjectBedType::EngineeringPlate);
            f.printer.pellet_modded_printer = true;
            f.printer.support_chamber_temp_control = true;
            f
        },
        toggle(),
    ));
    cases.push(case(
        "filament page no bed type",
        &[],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.project_bed_type = None;
            f
        },
        toggle(),
    ));

    // Setting Overrides: dependency, checked state, machine gates, ironing.
    cases.push(case(
        "overrides enabled all",
        &[
            ("filament_retraction_length", "0.8"),
            ("filament_retract_after_wipe", "20%"),
            ("filament_long_retractions_when_cut", "1"),
            ("filament_ironing_spacing", "0.1"),
        ],
        {
            let mut f = facts(FilamentRulePage::SettingOverrides);
            f.printer.enable_long_retraction_when_cut = 2;
            f
        },
        toggle(),
    ));
    cases.push(case(
        "overrides machine disabled",
        &[
            ("filament_retraction_length", "0"),
            ("filament_long_retractions_when_cut", "1"),
            ("filament_ironing_flow", "nil"),
        ],
        facts(FilamentRulePage::SettingOverrides),
        toggle(),
    ));
    cases.push(case(
        "overrides nil retraction length",
        &[
            ("filament_retraction_length", "nil"),
            ("filament_retract_before_wipe", "nil"),
            ("filament_retraction_distances_when_cut", "1.2"),
        ],
        {
            let mut f = facts(FilamentRulePage::SettingOverrides);
            f.printer.enable_long_retraction_when_cut = 2;
            f
        },
        toggle(),
    ));

    // Multimaterial page branches.
    cases.push(case(
        "multimaterial default",
        &[],
        facts(FilamentRulePage::Multimaterial),
        toggle(),
    ));
    cases.push(case(
        "multimaterial bbl multi nozzle",
        &[
            ("long_retractions_when_ec", "1"),
            ("filament_multitool_ramming", "1"),
        ],
        {
            let mut f = facts(FilamentRulePage::Multimaterial);
            f.is_bbl_printer = true;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f.printer.extruder_max_nozzle_count = vec![Some(2)];
            f
        },
        toggle(),
    ));
    cases.push(case(
        "multimaterial type1 single nozzle",
        &[("long_retractions_when_ec", "0")],
        {
            let mut f = facts(FilamentRulePage::Multimaterial);
            f.printer.wipe_tower_type = WipeTowerType::Type1;
            f.printer.extruder_max_nozzle_count = vec![Some(1), Some(2)];
            f
        },
        toggle(),
    ));

    // Update checks: max volumetric speed and ironing spacing.
    cases.push(case(
        "update resets max speed and ironing",
        &[
            ("filament_max_volumetric_speed", "0.2"),
            ("filament_ironing_spacing", "0.02,nil,0.5"),
        ],
        facts(FilamentRulePage::Filament),
        update(&["ok", "cancel"]),
    ));
    cases.push(case(
        "update keeps valid values",
        &[
            ("filament_max_volumetric_speed", "1.5"),
            ("filament_ironing_spacing", "nil,0.05"),
        ],
        facts(FilamentRulePage::Filament),
        update(&[]),
    ));

    // Build-handler checks and Tab::on_value_change filament branches.
    cases.push(case(
        "recommended range unknown type",
        &[
            ("filament_type", "PLA"),
            ("nozzle_temperature_range_low", "170"),
            ("nozzle_temperature_range_high", "320"),
        ],
        facts(FilamentRulePage::Filament),
        change("nozzle_temperature_range_low", "170", &["ok"]),
    ));
    cases.push(case(
        "recommended range inverted unknown",
        &[
            ("filament_type", "MYSTERY"),
            ("nozzle_temperature_range_low", "320"),
            ("nozzle_temperature_range_high", "170"),
        ],
        facts(FilamentRulePage::Filament),
        change("nozzle_temperature_range_high", "170", &["cancel"]),
    ));
    cases.push(case(
        "nozzle temperature out of range",
        &[
            ("filament_type", "PLA"),
            ("nozzle_temperature_range_low", "180"),
            ("nozzle_temperature_range_high", "240"),
            ("nozzle_temperature", "260"),
        ],
        facts(FilamentRulePage::Filament),
        change("nozzle_temperature", "260", &["ok"]),
    ));
    cases.push(case(
        "initial layer temperature out of range",
        &[
            ("filament_type", "PETG"),
            ("nozzle_temperature_range_low", "190"),
            ("nozzle_temperature_range_high", "260"),
            ("nozzle_temperature_initial_layer", "170"),
        ],
        facts(FilamentRulePage::Filament),
        change("nozzle_temperature_initial_layer", "170", &["no"]),
    ));
    cases.push(case(
        "adaptive model invalid",
        &[("adaptive_pressure_advance_model", "1,2")],
        facts(FilamentRulePage::Filament),
        change("adaptive_pressure_advance_model", "1,2", &["ok"]),
    ));
    cases.push(case(
        "adaptive model valid",
        &[("adaptive_pressure_advance_model", "0.2,0.3,400")],
        facts(FilamentRulePage::Filament),
        change("adaptive_pressure_advance_model", "0.2,0.3,400", &[]),
    ));
    cases.push(case(
        "chamber high and minimal clamp",
        &[
            ("filament_type", "PLA"),
            ("chamber_temperature", "80"),
            ("chamber_minimal_temperature", "90"),
        ],
        facts(FilamentRulePage::Filament),
        change("chamber_temperature", "80", &["ok", "cancel"]),
    ));
    cases.push(case(
        "chamber minimal only",
        &[
            ("filament_type", "PLA"),
            ("chamber_temperature", "45"),
            ("chamber_minimal_temperature", "60"),
        ],
        facts(FilamentRulePage::Filament),
        change("chamber_minimal_temperature", "60", &["ok"]),
    ));
    cases.push(case(
        "retract after wipe clamps to before",
        &[
            ("filament_retract_before_wipe", "20%"),
            ("filament_retract_after_wipe", "50%"),
            ("filament_max_volumetric_speed", "1"),
        ],
        facts(FilamentRulePage::SettingOverrides),
        change("filament_retract_after_wipe#0", "90%", &[]),
    ));
    cases.push(case(
        "retract before wipe clamp incoming",
        &[
            ("filament_retract_before_wipe", "20%"),
            ("filament_retract_after_wipe", "50%"),
            ("filament_max_volumetric_speed", "1"),
        ],
        facts(FilamentRulePage::SettingOverrides),
        change("filament_retract_before_wipe#0", "150%", &[]),
    ));
    cases.push(case(
        "pellet flow converts diameter",
        &[
            ("pellet_flow_coefficient", "0.5"),
            ("filament_max_volumetric_speed", "1"),
        ],
        facts(FilamentRulePage::Filament),
        change("pellet_flow_coefficient", "0.5", &[]),
    ));
    cases.push(case(
        "diameter converts pellet flow",
        &[
            ("filament_diameter", "1.75"),
            ("filament_max_volumetric_speed", "1"),
        ],
        facts(FilamentRulePage::Filament),
        change("filament_diameter", "1.75", &[]),
    ));
    cases.push(case(
        "long retractions indexed field has no warning on",
        &[
            ("filament_long_retractions_when_cut", "1"),
            ("filament_max_volumetric_speed", "1"),
        ],
        facts(FilamentRulePage::SettingOverrides),
        change("filament_long_retractions_when_cut#0", "1", &[]),
    ));
    cases.push(case(
        "long retractions indexed field has no warning off",
        &[
            ("filament_long_retractions_when_cut", "0"),
            ("filament_max_volumetric_speed", "1"),
        ],
        facts(FilamentRulePage::SettingOverrides),
        change("filament_long_retractions_when_cut#0", "0", &[]),
    ));

    cases.extend(super::filament_variant_cases::cases());
    cases
}
