use std::collections::BTreeMap;

use ares_core::PrinterStructure;
use ares_core::config_rules::{ConfigRuleFacts, FilamentRuleFacts};

use super::super::cases::{Case, CaseCall, context, page};
use super::super::tokens::{Rng, random_value};
use super::common::VALUE_KEYS;

pub(super) fn random_value_facts(rng: &mut Rng, index: usize) -> ConfigRuleFacts {
    let mut facts = context(index);
    facts.page = page((rng.next() % 5) as usize);
    facts.is_bbl_printer = rng.next() & 1 == 0;
    let filament_count = 1 + (rng.next() % 3) as usize;
    let types = ["PLA", "PETG", "TPU", "ABS", "PVA"];
    facts.filaments = (0..filament_count)
        .map(|_| FilamentRuleFacts {
            filament_type: types[(rng.next() % types.len() as u64) as usize].to_owned(),
            filament_soluble: rng.next().is_multiple_of(5),
            filament_is_support: rng.next() & 1 == 0,
        })
        .collect();
    facts.mixed_filaments = (0..filament_count).map(|_| rng.next() & 1 == 0).collect();
    if rng.next() & 1 == 0 {
        facts.model_materials.push("TPU".to_owned());
    }
    facts.has_variable_layer = rng.next() & 1 == 0;
    facts.no_warn_mixed_sublayer_variable_layer = rng.next() & 1 == 0;
    for key in ["support_filament", "sparse_infill_filament_id"] {
        if rng.next() & 1 == 0 {
            facts
                .plate_filament_ids
                .insert(key.to_owned(), (rng.next() % 2) as i64);
        }
    }
    let limits = [0.0, 0.05, 0.1, 0.2, 0.3, 0.5];
    facts.printer.min_layer_height = vec![limits[(rng.next() % limits.len() as u64) as usize]];
    facts.printer.max_layer_height = vec![limits[(rng.next() % limits.len() as u64) as usize]];
    facts.printer.printer_structure = if rng.next().is_multiple_of(3) {
        PrinterStructure::I3
    } else {
        PrinterStructure::Undefine
    };
    facts
}

pub fn random_cases(count: usize) -> Vec<Case> {
    let mut rng = Rng::new(0x665b_2026_1229);
    let mut cases = Vec::with_capacity(count);
    let answer_words = ["ok", "yes", "no", "cancel"];
    let tab_keys = [
        "support_type",
        "support_filament",
        "support_interface_filament",
        "make_overhang_printable",
    ];
    for index in 0..count {
        let facts = random_value_facts(&mut rng, index);
        let mut entries: BTreeMap<&'static str, String> = BTreeMap::new();
        let picks = (rng.next() % 12) as usize;
        for _ in 0..picks {
            let key = if rng.next() & 1 == 0 {
                VALUE_KEYS[(rng.next() % VALUE_KEYS.len() as u64) as usize]
            } else {
                let keys = super::super::cases::rule_keys();
                keys[(rng.next() % keys.len() as u64) as usize]
            };
            if let Some(value) = random_value(&mut rng, key) {
                entries.insert(key, value);
            }
        }
        let answer_count = 1 + (rng.next() % 6) as usize;
        let scripted: Vec<&'static str> = (0..answer_count)
            .map(|_| answer_words[(rng.next() % 4) as usize])
            .collect();
        let checkboxes: Vec<bool> = (0..answer_count).map(|_| rng.next() & 1 == 0).collect();
        let call = match rng.next() % 5 {
            0 | 1 => CaseCall::Update {
                answers: scripted,
                checkboxes,
            },
            2 => CaseCall::CheckLayerHeight {
                answers: scripted,
                checkboxes,
            },
            3 => CaseCall::ShowSpiral {
                is_object_config: rng.next() & 1 == 0,
                answers: scripted,
                checkboxes,
            },
            _ => {
                let opt_key = tab_keys[(rng.next() % tab_keys.len() as u64) as usize];
                let value = match opt_key {
                    "support_type" => [
                        "normal(auto)",
                        "tree(auto)",
                        "normal(manual)",
                        "tree(manual)",
                    ][(rng.next() % 4) as usize],
                    "support_filament" | "support_interface_filament" => {
                        ["0", "1", "2", "3"][(rng.next() % 4) as usize]
                    }
                    _ => ["0", "1"][(rng.next() % 2) as usize],
                };
                entries.insert(opt_key, value.to_owned());
                CaseCall::Tab {
                    opt_key,
                    value,
                    answers: scripted,
                    checkboxes,
                }
            }
        };
        cases.push(Case {
            label: format!("value random {index}"),
            config: entries,
            facts,
            call,
        });
    }
    cases
}
