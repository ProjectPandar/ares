use std::collections::BTreeMap;

use ares_core::config_rules::{ConfigRuleFacts, FilamentRuleFacts};

use super::super::cases::{Case, CaseCall, context};

pub(super) const VALUE_KEYS: &[&str] = &[
    "layer_height",
    "ironing_spacing",
    "support_ironing_spacing",
    "initial_layer_print_height",
    "xy_hole_compensation",
    "xy_contour_compensation",
    "elefant_foot_compensation",
    "enable_wrapping_detection",
    "spiral_mode",
    "alternate_extra_wall",
    "enable_prime_tower",
    "wipe_tower_wall_type",
    "enable_support",
    "detect_overhang_wall",
    "support_style",
    "support_type",
    "support_filament",
    "support_interface_filament",
    "wipe_tower_filament",
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "sparse_infill_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
    "enable_mixed_color_sublayer",
    "seam_slope_type",
    "seam_slope_start_height",
    "skin_infill_depth",
    "infill_lock_depth",
    "fuzzy_skin_mode",
    "wall_generator",
    "make_overhang_printable",
    "support_top_z_distance",
    "support_interface_pattern",
    "independent_support_layer_height",
];

pub(super) fn config(entries: &[(&'static str, &'static str)]) -> BTreeMap<&'static str, String> {
    entries
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect()
}

pub(super) fn facts(index: usize) -> ConfigRuleFacts {
    let mut facts = context(index);
    facts.filaments = vec![FilamentRuleFacts {
        filament_type: "PLA".to_owned(),
        ..FilamentRuleFacts::default()
    }];
    facts
}

pub(super) fn case(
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

pub(super) fn answers(values: &[&'static str]) -> Vec<&'static str> {
    values.to_vec()
}

pub(super) fn update(values: &[&'static str]) -> CaseCall {
    CaseCall::Update {
        answers: answers(values),
        checkboxes: Vec::new(),
    }
}
