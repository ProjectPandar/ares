use std::collections::BTreeMap;

use crate::{
    BeltRotationAxis, GCodeFlavor, OptionMode, PrinterStructure, ProjectBedType, WipeTowerType,
};

/// Printer option keys read by `PrinterRuleFacts` and the printer panel: one list owned by core.
pub const PRINTER_RULE_KEYS: &[&str] = &[
    "printer_model",
    "printer_variant",
    "nozzle_diameter",
    "support_multi_bed_types",
    "support_fast_purge_mode",
    "extruder_max_nozzle_count",
    "default_bed_type",
    "extruder_type",
    "extruder_variant_list",
    "default_nozzle_volume_type",
    "gcode_flavor",
    "belt_printer",
    "belt_slice_rotation",
    "belt_slice_rotation_angle",
    "machine_max_junction_deviation",
    "single_extruder_multi_material",
    "wipe_tower_type",
    "enable_belt_purge_tower",
    "purge_in_prime_tower",
    "printer_structure",
    "min_layer_height",
    "max_layer_height",
    "auxiliary_fan",
    "support_air_filtration",
    "pellet_modded_printer",
    "support_chamber_temp_control",
    "enable_long_retraction_when_cut",
    "retract_before_wipe",
    "retract_after_wipe",
];

/// Filament selector keys carried through the process config (`ConfigManipulation.cpp:639-666`).
pub const PLATE_FILAMENT_SELECTOR_KEYS: &[&str] = &[
    "support_filament",
    "support_interface_filament",
    "wipe_tower_filament",
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "sparse_infill_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
];

/// Filament tab page whose rules are evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilamentRulePage {
    Cooling,
    Filament,
    SettingOverrides,
    Multimaterial,
}

/// Page whose process settings are being evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigRulePage {
    Global,
    Plate,
    Object,
    Part,
    HeightRange,
}

/// Editable printer-preset facts read by the GUI configuration rules.
#[derive(Clone, Debug, PartialEq)]
pub struct PrinterRuleFacts {
    pub gcode_flavor: GCodeFlavor,
    pub belt_printer: bool,
    pub belt_slice_rotation: BeltRotationAxis,
    pub belt_slice_rotation_angle: f64,
    /// First value of `machine_max_junction_deviation`; zero when the vector is empty.
    pub machine_max_junction_deviation: f64,
    pub single_extruder_multi_material: bool,
    pub wipe_tower_type: WipeTowerType,
    pub enable_belt_purge_tower: bool,
    pub purge_in_prime_tower: bool,
    pub support_wrapping_detection: bool,
    pub printer_structure: PrinterStructure,
    pub min_layer_height: Vec<f64>,
    pub max_layer_height: Vec<f64>,
    /// `extruder_max_nozzle_count`, `None` for a nullable `nil` element.
    pub extruder_max_nozzle_count: Vec<Option<i64>>,
    pub auxiliary_fan: bool,
    pub support_air_filtration: bool,
    pub support_multi_bed_types: bool,
    pub pellet_modded_printer: bool,
    pub support_chamber_temp_control: bool,
    pub enable_long_retraction_when_cut: i64,
    pub nozzle_diameter: Vec<f64>,
    pub retract_before_wipe: Vec<f64>,
    pub retract_after_wipe: Vec<f64>,
}

/// Filament-preset facts read by the support/filament value-change dialogs.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentRuleFacts {
    pub filament_type: String,
    pub filament_soluble: bool,
    pub filament_is_support: bool,
}

/// Typed facts for the upstream `ConfigManipulation` GUI rules.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigRuleFacts {
    pub printer: PrinterRuleFacts,
    pub page: ConfigRulePage,
    pub filament_page: FilamentRulePage,
    pub project_bed_type: Option<ProjectBedType>,
    pub mode: OptionMode,
    pub variant_index: i32,
    pub is_bbl_printer: bool,
    pub filaments: Vec<FilamentRuleFacts>,
    pub mixed_filaments: Vec<bool>,
    pub model_materials: Vec<String>,
    pub has_variable_layer: bool,
    pub no_warn_mixed_sublayer_variable_layer: bool,
    pub plate_filament_ids: BTreeMap<String, i64>,
}

impl ConfigRuleFacts {
    pub(crate) fn is_global_config(&self) -> bool {
        self.page == ConfigRulePage::Global
    }

    pub(crate) fn is_plate_config(&self) -> bool {
        self.page == ConfigRulePage::Plate
    }
}

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    DynamicPrintConfig, decode_config_value_by_key, encode_config_value_by_key, option_definition,
};

fn encode_string_array(key: &str, value: &Value, items: &[Value]) -> Result<String, String> {
    let json = value.to_string();
    if let Ok(token) = encode_config_value_by_key(key, &json) {
        return Ok(token);
    }
    let mut elements = Vec::new();
    for item in items {
        let text = item.as_str().expect("string element");
        let decoded = decode_config_value_by_key(key, text)
            .map_err(|error| format!("{key} = {text:?}: {error}"))?;
        let decoded: Vec<Value> =
            serde_json::from_str(&decoded).map_err(|error| format!("{key} = {text:?}: {error}"))?;
        elements.extend(decoded);
    }
    let json = serde_json::to_string(&elements).map_err(|error| format!("{key}: {error}"))?;
    encode_config_value_by_key(key, &json).map_err(|error| format!("{key} = {json}: {error}"))
}

/// Preset documents store boolean options as "true"/"false"; `ConfigOptionBool` only
/// deserializes "1"/"0", so normalize those text values for boolean option kinds.
fn bool_preset_text(key: &str, text: &str) -> Option<String> {
    let kind = option_definition(key)?.kind;
    if !matches!(
        kind,
        crate::OptionValueKind::Bool
            | crate::OptionValueKind::Bools
            | crate::OptionValueKind::BoolsNullable
    ) {
        return None;
    }
    let mut mapped = Vec::new();
    for part in text.split(',') {
        mapped.push(match part.trim().to_ascii_lowercase().as_str() {
            "true" => "1",
            "false" => "0",
            "1" => "1",
            "0" => "0",
            "nil" => "nil",
            _ => return None,
        });
    }
    Some(mapped.join(","))
}

/// Builds the core configuration from the web `OptionMap` JSON values, reporting every
/// unknown key or malformed token instead of silently substituting a default.
pub fn config_from_option_map(
    values: &BTreeMap<String, Value>,
) -> Result<DynamicPrintConfig, String> {
    let mut config = DynamicPrintConfig::full_print_config();
    for (key, value) in values {
        if option_definition(key).is_none() {
            return Err(format!("unknown config option key {key:?}"));
        }
        let token = match value {
            Value::String(text) => bool_preset_text(key, text).unwrap_or_else(|| text.clone()),
            Value::Null => "nil".to_owned(),
            Value::Array(items) if items.iter().all(Value::is_string) => {
                encode_string_array(key, value, items)?
            }
            other => encode_config_value_by_key(key, &other.to_string())
                .map_err(|error| format!("{key} = {other}: {error}"))?,
        };
        config
            .set_deserialize_strict(key, &token)
            .map_err(|error| format!("{key} = {token:?}: {error}"))?;
    }
    Ok(config)
}

fn enum_option<T: DeserializeOwned>(config: &DynamicPrintConfig, key: &str) -> Result<T, String> {
    let token = config.token(key).unwrap_or("");
    let json = decode_config_value_by_key(key, token).map_err(|error| format!("{key}: {error}"))?;
    serde_json::from_str(&json).map_err(|error| format!("{key} = {token:?}: {error}"))
}

fn json_option<T: DeserializeOwned>(config: &DynamicPrintConfig, key: &str) -> Result<T, String> {
    let token = config.token(key).unwrap_or("");
    let json = decode_config_value_by_key(key, token).map_err(|error| format!("{key}: {error}"))?;
    serde_json::from_str(&json).map_err(|error| format!("{key} = {token:?}: {error}"))
}

impl PrinterRuleFacts {
    /// Reads every printer fact from the printer option map (through its `DynamicPrintConfig`
    /// registry defaults) and reports an unknown enum text as an error.
    pub fn from_config(
        config: &DynamicPrintConfig,
        support_wrapping_detection: bool,
    ) -> Result<Self, String> {
        let junction: Vec<Option<f64>> = json_option(config, "machine_max_junction_deviation")?;
        Ok(Self {
            gcode_flavor: enum_option(config, "gcode_flavor")?,
            belt_printer: config.option("belt_printer").bool(),
            belt_slice_rotation: enum_option(config, "belt_slice_rotation")?,
            belt_slice_rotation_angle: config.option("belt_slice_rotation_angle").float(),
            machine_max_junction_deviation: junction.first().copied().flatten().unwrap_or(0.0),
            single_extruder_multi_material: config.option("single_extruder_multi_material").bool(),
            wipe_tower_type: enum_option(config, "wipe_tower_type")?,
            enable_belt_purge_tower: config.option("enable_belt_purge_tower").bool(),
            purge_in_prime_tower: config.option("purge_in_prime_tower").bool(),
            support_wrapping_detection,
            printer_structure: enum_option(config, "printer_structure")?,
            min_layer_height: json_option(config, "min_layer_height")?,
            max_layer_height: json_option(config, "max_layer_height")?,
            extruder_max_nozzle_count: json_option(config, "extruder_max_nozzle_count")?,
            auxiliary_fan: config.option("auxiliary_fan").bool(),
            support_air_filtration: config.option("support_air_filtration").bool(),
            support_multi_bed_types: config.option("support_multi_bed_types").bool(),
            pellet_modded_printer: config.option("pellet_modded_printer").bool(),
            support_chamber_temp_control: config.option("support_chamber_temp_control").bool(),
            enable_long_retraction_when_cut: config.option("enable_long_retraction_when_cut").int(),
            nozzle_diameter: json_option(config, "nozzle_diameter")?,
            retract_before_wipe: json_option(config, "retract_before_wipe")?,
            retract_after_wipe: json_option(config, "retract_after_wipe")?,
        })
    }
}
