//! `PublishSettings.cpp:22-368`: keys, allowlists, dirty keys and naming.

use std::collections::BTreeSet;

use crate::profiles::PresetSelection;
use crate::project::raw_settings::RawConfigValue;

use super::ConfigMap;

pub fn publish_base_key(key: &str) -> &str {
    key.split_once('#').map_or(key, |(base, _)| base)
}

pub fn publish_key_index(key: &str) -> Option<usize> {
    let (_, suffix) = key.split_once('#')?;
    if suffix.is_empty() || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let index = suffix.parse::<usize>().ok()?;
    (index <= 1_000_000).then_some(index)
}

const STRUCTURAL_KEYS: &[&str] = &[
    "printer_settings_id",
    "filament_settings_id",
    "print_settings_id",
    "sla_print_settings_id",
    "sla_material_settings_id",
    "compatible_printers",
    "compatible_prints",
    "compatible_printers_condition",
    "compatible_prints_condition",
    "default_filament_profile",
    "default_print_profile",
    "default_sla_print_profile",
    "default_sla_material_profile",
    "extruder_count",
    "bed_shape",
    "inherits",
    "inherits_group",
    "printer_technology",
    "printer_model",
    "printer_variant",
    "physical_printer_settings_id",
    "filament_ids",
    "different_settings_to_system",
];

const MIXED_KEYS: &[&str] = &[
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_gradient",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
    "filament_mixed_gradient_range",
    "filament_mixed_sublayer_ratios",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublishablePrinterOption {
    pub key: &'static str,
    pub icon: &'static str,
}

const PRINTER_RETRACTION_OPTIONS: &[PublishablePrinterOption] = &[
    PublishablePrinterOption {
        key: "retraction_length",
        icon: "printer_extruder_retraction#length",
    },
    PublishablePrinterOption {
        key: "retract_restart_extra",
        icon: "printer_extruder_retraction#extra-length-on-restart",
    },
    PublishablePrinterOption {
        key: "retraction_speed",
        icon: "printer_extruder_retraction#retraction-speed",
    },
    PublishablePrinterOption {
        key: "deretraction_speed",
        icon: "printer_extruder_retraction#deretraction-speed",
    },
    PublishablePrinterOption {
        key: "retraction_minimum_travel",
        icon: "printer_extruder_retraction#travel-distance-threshold",
    },
    PublishablePrinterOption {
        key: "retract_when_changing_layer",
        icon: "printer_extruder_retraction#retract-on-layer-change",
    },
    PublishablePrinterOption {
        key: "wipe",
        icon: "printer_extruder_retraction#wipe-while-retracting",
    },
    PublishablePrinterOption {
        key: "wipe_distance",
        icon: "printer_extruder_retraction#wipe-distance",
    },
    PublishablePrinterOption {
        key: "retract_before_wipe",
        icon: "printer_extruder_retraction#retract-amount-before-wipe",
    },
    PublishablePrinterOption {
        key: "retract_after_wipe",
        icon: "printer_extruder_retraction#retract-amount-after-wipe",
    },
];

const PRINTER_Z_HOP_OPTIONS: &[PublishablePrinterOption] = &[
    PublishablePrinterOption {
        key: "retract_lift_enforce",
        icon: "printer_extruder_z_hop#on-surfaces",
    },
    PublishablePrinterOption {
        key: "z_hop_types",
        icon: "printer_extruder_z_hop#z-hop-type",
    },
    PublishablePrinterOption {
        key: "z_hop",
        icon: "printer_extruder_z_hop#z-hop-height",
    },
    PublishablePrinterOption {
        key: "travel_slope",
        icon: "printer_extruder_z_hop#traveling-angle",
    },
    PublishablePrinterOption {
        key: "retract_lift_above",
        icon: "printer_extruder_z_hop#only-lift-z-above",
    },
    PublishablePrinterOption {
        key: "retract_lift_below",
        icon: "printer_extruder_z_hop#only-lift-z-below",
    },
];

const PRINTER_KEYS: &[&str] = &[
    "retraction_length",
    "retract_restart_extra",
    "retraction_speed",
    "deretraction_speed",
    "retraction_minimum_travel",
    "retract_when_changing_layer",
    "wipe",
    "wipe_distance",
    "retract_before_wipe",
    "retract_after_wipe",
    "retract_lift_enforce",
    "z_hop_types",
    "z_hop",
    "travel_slope",
    "retract_lift_above",
    "retract_lift_below",
];

pub fn publish_structural_keys() -> &'static [&'static str] {
    STRUCTURAL_KEYS
}

pub fn publish_mixed_keys() -> &'static [&'static str] {
    MIXED_KEYS
}

pub fn publishable_printer_retraction_options() -> &'static [PublishablePrinterOption] {
    PRINTER_RETRACTION_OPTIONS
}

pub fn publishable_printer_z_hop_options() -> &'static [PublishablePrinterOption] {
    PRINTER_Z_HOP_OPTIONS
}

pub fn publishable_printer_keys() -> &'static [&'static str] {
    PRINTER_KEYS
}

pub fn is_structural_key(key: &str) -> bool {
    STRUCTURAL_KEYS.contains(&key)
}

pub fn is_mixed_key(key: &str) -> bool {
    MIXED_KEYS.contains(&key)
}

pub fn is_printer_key(key: &str) -> bool {
    PRINTER_KEYS.contains(&key)
}

const MATERIAL_TYPES: &[&str] = &[
    "ABS",
    "ABS-CF",
    "ABS-GF",
    "ASA",
    "ASA-CF",
    "ASA-GF",
    "ASA-AERO",
    "BVOH",
    "CoPE",
    "EVA",
    "FLEX",
    "HIPS",
    "PA",
    "PA-CF",
    "PA-GF",
    "PA6",
    "PA6-CF",
    "PA6-GF",
    "PA11",
    "PA11-CF",
    "PA11-GF",
    "PA12",
    "PA12-CF",
    "PA12-GF",
    "PAHT",
    "PAHT-CF",
    "PAHT-GF",
    "PC",
    "PC-ABS",
    "PC-CF",
    "PC-PBT",
    "PCL",
    "PCTG",
    "PE",
    "PE-CF",
    "PE-GF",
    "PEI-1010",
    "PEI-1010-CF",
    "PEI-1010-GF",
    "PEI-9085",
    "PEI-9085-CF",
    "PEI-9085-GF",
    "PEEK",
    "PEEK-CF",
    "PEEK-GF",
    "PEKK",
    "PEKK-CF",
    "PES",
    "PET",
    "PET-CF",
    "PET-GF",
    "PETG",
    "PETG-CF",
    "PETG-GF",
    "PHA",
    "PI",
    "PLA",
    "PLA-AERO",
    "PLA-CF",
    "POM",
    "PP",
    "PP-CF",
    "PP-GF",
    "PPA-CF",
    "PPA-GF",
    "PPS",
    "PPS-CF",
    "PPSU",
    "PSU",
    "PVA",
    "PVB",
    "PVDF",
    "SBS",
    "TPI",
    "TPS",
    "TPU",
];

pub fn normalize_filament_type(value: &str) -> String {
    if value.is_empty() || MATERIAL_TYPES.contains(&value) {
        return value.to_owned();
    }
    if let Some((base, _)) = value.split_once(' ')
        && MATERIAL_TYPES.contains(&base)
    {
        return base.to_owned();
    }
    value.to_owned()
}

pub(crate) fn make_publish_universal_raw(config: &mut ConfigMap) {
    for key in ["compatible_printers", "compatible_prints"] {
        if let Some(value) = config.get_mut(key) {
            if matches!(value, RawConfigValue::List(_) | RawConfigValue::Text(_)) {
                *value = RawConfigValue::List(Vec::new());
            }
        }
    }
    for key in [
        "compatible_printers_condition",
        "compatible_prints_condition",
    ] {
        if config.contains_key(key) {
            config.insert(key.to_owned(), RawConfigValue::Text(String::new()));
        }
    }
}

pub fn publish_material_base_name(preset_name: &str) -> String {
    if preset_name.is_empty() {
        return String::new();
    }
    match preset_name.find('@') {
        Some(position) => preset_name[..position].trim_end().to_owned(),
        None => preset_name.to_owned(),
    }
}

pub fn collect_dirty_settings_keys(selection: &PresetSelection) -> Vec<String> {
    let mut keys = BTreeSet::new();
    for options in [
        &selection.process.dirty_options,
        &selection.printer.dirty_options,
        &selection.filament.dirty_options,
    ] {
        keys.extend(options.iter().cloned());
    }
    keys.into_iter().collect()
}
