use std::collections::BTreeMap;

use ares_core::ProjectBedType;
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

pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    // Two extruder variants and a system preset with its own filament columns.
    cases.push(case(
        "two variant filament toggle column 1",
        &[
            ("enable_pressure_advance", "0,1"),
            ("pressure_advance", "0.02,0.04"),
            ("adaptive_pressure_advance", "0,1"),
            ("adaptive_pressure_advance_overhangs", "0,1"),
            ("volumetric_speed_coefficients", "0 0 0 0 0 0,1 2 3 4 5 6"),
        ],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        toggle(),
    ));
    cases.push(case(
        "two variant overrides column 1",
        &[
            ("filament_retraction_length", "0.8,0.8"),
            ("filament_retraction_speed", "40,50"),
            ("filament_z_hop", "nil,0.4"),
            ("filament_retract_before_wipe", "20%,50%"),
            ("filament_retract_after_wipe", "30%,60%"),
            ("filament_ironing_flow", "nil,10"),
            ("filament_ironing_spacing", "0.2,nil"),
        ],
        {
            let mut f = facts(FilamentRulePage::SettingOverrides);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        toggle(),
    ));
    cases.push(case(
        "two variant wipe column 1 clamps",
        &[
            ("filament_retract_before_wipe", "20%,50%"),
            ("filament_retract_after_wipe", "30%,60%"),
            ("filament_max_volumetric_speed", "1,1"),
        ],
        {
            let mut f = facts(FilamentRulePage::SettingOverrides);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f.printer.retract_before_wipe = vec![20.0, 50.0];
            f.printer.retract_after_wipe = vec![30.0, 60.0];
            f
        },
        change("filament_retract_after_wipe#1", "90%", &[]),
    ));
    cases.push(case(
        "two variant nozzle temperature column 1 warns",
        &[
            ("filament_type", "PLA"),
            ("nozzle_temperature_range_low", "180,190"),
            ("nozzle_temperature_range_high", "240,250"),
            ("nozzle_temperature", "230,260"),
        ],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        change("nozzle_temperature", "260", &["ok"]),
    ));
    cases.push(case(
        "two variant adaptive model column 1 warns",
        &[("adaptive_pressure_advance_model", "0.2,0.3,400;1,2")],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        change("adaptive_pressure_advance_model", "1,2", &["ok"]),
    ));
    cases.push(case(
        "filament type change checks update rules",
        &[
            ("filament_type", "PETG"),
            ("filament_max_volumetric_speed", "0.2"),
        ],
        facts(FilamentRulePage::Filament),
        change("filament_type", "PETG", &["ok"]),
    ));
    cases.push(case(
        "max volumetric speed threshold keeps half",
        &[("filament_max_volumetric_speed", "0.5")],
        facts(FilamentRulePage::Filament),
        update(&[]),
    ));
    cases.push(case(
        "max volumetric speed below threshold resets",
        &[("filament_max_volumetric_speed", "0.49")],
        facts(FilamentRulePage::Filament),
        update(&["ok"]),
    ));
    cases.push(case(
        "system preset other columns support material",
        &[
            ("filament_type", "TPU"),
            ("filament_soluble", "0"),
            ("filament_is_support", "1"),
        ],
        {
            let mut f = facts(FilamentRulePage::Filament);
            f.filaments = vec![
                FilamentRuleFacts {
                    filament_type: "PLA".to_owned(),
                    filament_soluble: false,
                    filament_is_support: false,
                },
                FilamentRuleFacts {
                    filament_type: "TPU".to_owned(),
                    filament_soluble: true,
                    filament_is_support: true,
                },
            ];
            f.model_materials = vec!["TPU".to_owned(), "PLA".to_owned()];
            f
        },
        toggle(),
    ));
    cases.push(case(
        "cooling paired fields no extra rule",
        &[
            ("fan_min_speed", "20"),
            ("fan_max_speed", "80"),
            ("fan_cooling_layer_time", "60"),
            ("slow_down_layer_time", "5"),
        ],
        facts(FilamentRulePage::Cooling),
        toggle(),
    ));
    cases.push(case(
        "two variant override ironing clears column 1",
        &[
            ("filament_retraction_length", "0.8,0.8"),
            ("filament_ironing_flow", "10,20"),
            ("filament_max_volumetric_speed", "1,1"),
        ],
        {
            let mut f = facts(FilamentRulePage::SettingOverrides);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        change("filament_ironing_flow", "nil", &[]),
    ));
    cases.push(case(
        "two variant override ironing restores column 1",
        &[
            ("filament_retraction_length", "0.8,0.8"),
            ("filament_ironing_flow", "nil,nil"),
            ("filament_max_volumetric_speed", "1,1"),
        ],
        {
            let mut f = facts(FilamentRulePage::SettingOverrides);
            f.variant_index = 1;
            f.printer.nozzle_diameter = vec![0.4, 0.4];
            f
        },
        change("filament_ironing_flow", "20", &[]),
    ));
    cases
}
