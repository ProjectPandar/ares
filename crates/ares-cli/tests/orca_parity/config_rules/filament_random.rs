use std::collections::BTreeMap;

use ares_core::ProjectBedType;
use ares_core::WipeTowerType;
use ares_core::config_rules::{ConfigRuleFacts, FilamentRuleFacts, FilamentRulePage};

use super::cases::{Case, CaseCall, context};
use super::tokens::Rng;

const BOOL_KEYS: &[&str] = &[
    "enable_overhang_bridge_fan",
    "slow_down_for_layer_cooling",
    "activate_air_filtration",
    "activate_air_filtration_during_print",
    "activate_air_filtration_on_completion",
    "enable_pressure_advance",
    "adaptive_pressure_advance",
    "filament_multitool_ramming",
    "long_retractions_when_ec",
    "filament_long_retractions_when_cut",
];
const FLOAT_KEYS: &[&str] = &[
    "filament_max_volumetric_speed",
    "pellet_flow_coefficient",
    "filament_diameter",
    "filament_retraction_length",
    "filament_retract_before_wipe",
    "filament_retract_after_wipe",
    "filament_ironing_spacing",
];
const INT_KEYS: &[&str] = &[
    "close_fan_the_first_x_layers",
    "nozzle_temperature_range_low",
    "nozzle_temperature_range_high",
    "nozzle_temperature",
    "nozzle_temperature_initial_layer",
    "chamber_temperature",
    "chamber_minimal_temperature",
];
const FILAMENT_TYPES: &[&str] = &["PLA", "PETG", "ABS", "PVA", "TPU", "MYSTERY"];

fn bools(rng: &mut Rng) -> &'static str {
    if rng.next() & 1 == 0 { "0" } else { "1" }
}
fn ints(rng: &mut Rng) -> &'static str {
    [
        "0", "45", "80", "170", "190", "220", "240", "260", "320", "400",
    ][(rng.next() % 10) as usize]
}
fn floats(rng: &mut Rng, key: &str) -> &'static str {
    if key == "filament_ironing_spacing"
        || key == "filament_retract_before_wipe"
        || key == "filament_retract_after_wipe"
    {
        [
            "nil", "0%", "20%", "50%", "100%", "150%", "0.02,nil", "0.1,0.2",
        ][(rng.next() % 8) as usize]
    } else if key == "pellet_flow_coefficient" || key == "filament_diameter" {
        ["0.2", "0.3", "0.5", "0.8", "1.5", "2.0", "3.0"][(rng.next() % 7) as usize]
    } else if key == "filament_max_volumetric_speed" {
        ["0", "0.2", "0.5", "1.5", "2.0", "3.0"][(rng.next() % 6) as usize]
    } else {
        ["nil", "0", "0.2", "0.5", "0.8", "1.5", "2.0", "3.0"][(rng.next() % 8) as usize]
    }
}

fn random_facts(rng: &mut Rng, index: usize) -> ConfigRuleFacts {
    let mut facts = context(index);
    facts.filament_page = [
        FilamentRulePage::Cooling,
        FilamentRulePage::Filament,
        FilamentRulePage::SettingOverrides,
        FilamentRulePage::Multimaterial,
    ][(rng.next() % 4) as usize];
    facts.project_bed_type = [
        None,
        Some(ProjectBedType::CoolPlate),
        Some(ProjectBedType::SupertackPlate),
        Some(ProjectBedType::TexturedCoolPlate),
        Some(ProjectBedType::EngineeringPlate),
        Some(ProjectBedType::HighTempPlate),
        Some(ProjectBedType::TexturedPeiPlate),
        Some(ProjectBedType::DefaultPlate),
    ][(rng.next() % 8) as usize];
    facts.is_bbl_printer = rng.next() & 1 == 0;
    facts.printer.auxiliary_fan = rng.next() & 1 == 0;
    facts.printer.support_air_filtration = rng.next() & 1 == 0;
    facts.printer.support_multi_bed_types = rng.next() & 1 == 0;
    facts.printer.pellet_modded_printer = rng.next() & 1 == 0;
    facts.printer.support_chamber_temp_control = rng.next() & 1 == 0;
    facts.printer.enable_long_retraction_when_cut = (rng.next() % 3) as i64;
    facts.printer.nozzle_diameter = if rng.next() & 1 == 0 {
        vec![0.4]
    } else {
        vec![0.4, 0.4]
    };
    facts.printer.retract_before_wipe = vec![(rng.next() % 101) as f64];
    facts.printer.retract_after_wipe = vec![(rng.next() % 101) as f64];
    facts.printer.wipe_tower_type =
        [WipeTowerType::Type1, WipeTowerType::Type2][(rng.next() % 2) as usize];
    facts.printer.extruder_max_nozzle_count = vec![Some(1 + (rng.next() % 2) as i64)];
    facts.filaments = vec![FilamentRuleFacts {
        filament_type: FILAMENT_TYPES[(rng.next() % FILAMENT_TYPES.len() as u64) as usize]
            .to_owned(),
        ..FilamentRuleFacts::default()
    }];
    facts
}

pub fn random_cases(count: usize) -> Vec<Case> {
    let mut rng = Rng::new(0x665d_2026_1229);
    let answers = ["ok", "yes", "no", "cancel"];
    let change_keys = [
        "nozzle_temperature_range_low",
        "nozzle_temperature_range_high",
        "nozzle_temperature",
        "nozzle_temperature_initial_layer",
        "adaptive_pressure_advance_model",
        "chamber_temperature",
        "chamber_minimal_temperature",
        "filament_retract_after_wipe#0",
        "filament_retract_before_wipe#0",
        "pellet_flow_coefficient",
        "filament_diameter",
        "filament_long_retractions_when_cut#0",
        "filament_max_volumetric_speed",
        "filament_ironing_spacing",
    ];
    let mut cases = Vec::with_capacity(count);
    for index in 0..count {
        let facts = random_facts(&mut rng, index);
        let mut entries: BTreeMap<&'static str, String> = BTreeMap::new();
        entries.insert(
            "filament_type",
            FILAMENT_TYPES[(rng.next() % FILAMENT_TYPES.len() as u64) as usize].to_owned(),
        );
        let picks = (rng.next() % 8) as usize;
        for _ in 0..picks {
            match rng.next() % 4 {
                0 => {
                    let key = BOOL_KEYS[(rng.next() % BOOL_KEYS.len() as u64) as usize];
                    entries.insert(key, bools(&mut rng).to_owned());
                }
                1 => {
                    let key = FLOAT_KEYS[(rng.next() % FLOAT_KEYS.len() as u64) as usize];
                    entries.insert(key, floats(&mut rng, key).to_owned());
                }
                2 => {
                    let key = INT_KEYS[(rng.next() % INT_KEYS.len() as u64) as usize];
                    entries.insert(key, ints(&mut rng).to_owned());
                }
                _ => {
                    entries.insert(
                        "adaptive_pressure_advance_model",
                        ["", "1,2", "0.2,0.3,400", "2,3,4"][(rng.next() % 4) as usize].to_owned(),
                    );
                }
            }
        }
        let answer_count = (rng.next() % 4) as usize;
        let scripted: Vec<&'static str> = (0..answer_count)
            .map(|_| answers[(rng.next() % 4) as usize])
            .collect();
        let checkboxes: Vec<bool> = (0..answer_count).map(|_| rng.next() & 1 == 0).collect();
        let call = match rng.next() % 3 {
            0 => CaseCall::FilamentToggle,
            1 => CaseCall::FilamentUpdate {
                answers: scripted,
                checkboxes,
            },
            _ => {
                let opt_key = change_keys[(rng.next() % change_keys.len() as u64) as usize];
                let value = if opt_key == "adaptive_pressure_advance_model" {
                    ["", "1,2", "0.2,0.3,400", "2,3,4"][(rng.next() % 4) as usize]
                } else if opt_key.starts_with("filament_retract") {
                    ["0%", "20%", "90%", "150%", "nil"][(rng.next() % 5) as usize]
                } else if opt_key.starts_with("nozzle_temperature")
                    || opt_key.starts_with("chamber")
                {
                    ints(&mut rng)
                } else if opt_key.starts_with("filament_long_retractions_when_cut") {
                    bools(&mut rng)
                } else if opt_key == "filament_ironing_spacing" {
                    ["0.02,nil", "nil", "0.1", "0.5,0.02"][(rng.next() % 4) as usize]
                } else if opt_key == "pellet_flow_coefficient" || opt_key == "filament_diameter" {
                    ["0.2", "0.5", "1.5", "2.0"][(rng.next() % 4) as usize]
                } else {
                    ["0", "0.2", "0.5", "1.5", "2.0"][(rng.next() % 5) as usize]
                };
                entries.insert(opt_key.split('#').next().unwrap(), value.to_owned());
                CaseCall::FilamentChange {
                    opt_key,
                    value,
                    answers: scripted,
                    checkboxes,
                }
            }
        };
        cases.push(Case {
            label: format!("filament random {index}"),
            config: entries,
            facts,
            call,
        });
    }
    cases
}
