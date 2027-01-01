use std::collections::BTreeMap;

use ares_core::OptionMode;
use ares_core::config_rules::{
    ConfigRuleFacts, ConfigRulePage, FilamentRuleFacts, FilamentRulePage, PRINTER_RULE_KEYS,
    PrinterRuleFacts, PrinterRulePage, ValueChangeState, config_from_option_map,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawFilament {
    filament_type: Option<String>,
    filament_soluble: Option<bool>,
    filament_is_support: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawFacts {
    printer: BTreeMap<String, Value>,
    page: Option<String>,
    filament_page: Option<String>,
    printer_page: Option<String>,
    bed_type: Option<String>,
    mode: Option<String>,
    variant_index: Option<i32>,
    is_bbl_printer: Option<bool>,
    #[serde(default)]
    filaments: Vec<RawFilament>,
    #[serde(default)]
    mixed_filaments: Vec<bool>,
    #[serde(default)]
    model_materials: Vec<String>,
    has_variable_layer: Option<bool>,
    no_warn_mixed_sublayer_variable_layer: Option<bool>,
    #[serde(default)]
    plate_filament_ids: BTreeMap<String, i64>,
}

impl RawFacts {
    pub(super) fn resolve(self) -> Result<ConfigRuleFacts, String> {
        let mut printer_map = self.printer;
        let wrapping = printer_map
            .remove("support_wrapping_detection")
            .map(|value| parse_bool_value(&value))
            .transpose()?
            .unwrap_or(true);
        let rule_keys = PRINTER_RULE_KEYS;
        let printer_map: BTreeMap<String, Value> = printer_map
            .into_iter()
            .filter(|(key, _)| rule_keys.contains(&key.as_str()))
            .collect();
        let printer_config = config_from_option_map(&printer_map)?;
        let printer = PrinterRuleFacts::from_config(&printer_config, wrapping)?;
        Ok(ConfigRuleFacts {
            printer,
            page: match self.page.as_deref().unwrap_or("global") {
                "global" => ConfigRulePage::Global,
                "plate" => ConfigRulePage::Plate,
                "object" => ConfigRulePage::Object,
                "part" => ConfigRulePage::Part,
                "heightRange" => ConfigRulePage::HeightRange,
                other => return Err(format!("unknown rule page {other}")),
            },
            filament_page: match self.filament_page.as_deref().unwrap_or("filament") {
                "cooling" => FilamentRulePage::Cooling,
                "filament" => FilamentRulePage::Filament,
                "setting_overrides" | "settingOverrides" => FilamentRulePage::SettingOverrides,
                "multimaterial" => FilamentRulePage::Multimaterial,
                other => return Err(format!("unknown filament page {other}")),
            },
            printer_page: match self.printer_page.as_deref().unwrap_or("basic") {
                "basic" => PrinterRulePage::BasicInformation,
                "machineGcode" | "machine_gcode" => PrinterRulePage::MachineGcode,
                "multimaterial" => PrinterRulePage::Multimaterial,
                "extruder" => PrinterRulePage::Extruder,
                "motionAbility" | "motion_ability" => PrinterRulePage::MotionAbility,
                "other" => PrinterRulePage::Other,
                other => return Err(format!("unknown printer page {other}")),
            },
            project_bed_type: self
                .bed_type
                .as_deref()
                .filter(|value| !value.is_empty())
                .map(|value| {
                    serde_json::from_value::<ares_core::ProjectBedType>(json!(value))
                        .map_err(|error| format!("unknown bed type {value:?}: {error}"))
                })
                .transpose()?,
            mode: match self.mode.as_deref().unwrap_or("simple") {
                "simple" => OptionMode::Simple,
                "advanced" => OptionMode::Advanced,
                "expert" => OptionMode::Expert,
                "develop" => OptionMode::Develop,
                other => return Err(format!("unknown settings mode {other}")),
            },
            variant_index: self.variant_index.unwrap_or(-1),
            is_bbl_printer: self.is_bbl_printer.unwrap_or(false),
            filaments: self
                .filaments
                .into_iter()
                .map(|filament| FilamentRuleFacts {
                    filament_type: filament.filament_type.unwrap_or_default(),
                    filament_soluble: filament.filament_soluble.unwrap_or(false),
                    filament_is_support: filament.filament_is_support.unwrap_or(false),
                })
                .collect(),
            mixed_filaments: self.mixed_filaments,
            model_materials: self.model_materials,
            has_variable_layer: self.has_variable_layer.unwrap_or(false),
            no_warn_mixed_sublayer_variable_layer: self
                .no_warn_mixed_sublayer_variable_layer
                .unwrap_or(false),
            plate_filament_ids: self.plate_filament_ids,
        })
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawState {
    #[serde(default)]
    support_material_overhangs_queried: bool,
    #[serde(default)]
    mixed_sublayer_warned: bool,
    #[serde(default)]
    last_sparse_infill_rotate_template_value: String,
    #[serde(default)]
    printer_was_belt: bool,
    #[serde(default)]
    printer_belt_synced_tilt_x: f64,
    #[serde(default)]
    printer_belt_synced_tilt_y: f64,
}

impl RawState {
    pub(super) fn into_state(self) -> ValueChangeState {
        ValueChangeState {
            support_material_overhangs_queried: self.support_material_overhangs_queried,
            mixed_sublayer_warned: self.mixed_sublayer_warned,
            last_sparse_infill_rotate_template_value: self.last_sparse_infill_rotate_template_value,
            printer_was_belt: self.printer_was_belt,
            printer_belt_synced_tilt_x: self.printer_belt_synced_tilt_x,
            printer_belt_synced_tilt_y: self.printer_belt_synced_tilt_y,
        }
    }

    pub(super) fn from_state(state: &ValueChangeState) -> Self {
        Self {
            support_material_overhangs_queried: state.support_material_overhangs_queried,
            mixed_sublayer_warned: state.mixed_sublayer_warned,
            last_sparse_infill_rotate_template_value: state
                .last_sparse_infill_rotate_template_value
                .clone(),
            printer_was_belt: state.printer_was_belt,
            printer_belt_synced_tilt_x: state.printer_belt_synced_tilt_x,
            printer_belt_synced_tilt_y: state.printer_belt_synced_tilt_y,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Request {
    #[serde(default)]
    pub(super) call: String,
    #[serde(default)]
    pub(super) config: BTreeMap<String, Value>,
    pub(super) facts: RawFacts,
    #[serde(default)]
    pub(super) state: RawState,
    pub(super) opt_key: Option<String>,
    #[serde(default)]
    pub(super) answers: Vec<String>,
    #[serde(default)]
    pub(super) checkboxes: Vec<bool>,
}

fn parse_bool_value(value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(value) => Ok(*value),
        Value::Number(number) => Ok(number.as_i64().unwrap_or(0) != 0),
        Value::String(text) => match text.to_ascii_lowercase().as_str() {
            "1" | "true" => Ok(true),
            "0" | "false" => Ok(false),
            other => Err(format!("unknown boolean text {other:?}")),
        },
        other => Err(format!("expected boolean, got {other}")),
    }
}
