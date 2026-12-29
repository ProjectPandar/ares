use std::collections::BTreeMap;

use crate::{BeltRotationAxis, GCodeFlavor, OptionMode, PrinterStructure, WipeTowerType};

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
}

/// Filament-preset facts read by the support/filament value-change dialogs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
