use crate::{BeltRotationAxis, GCodeFlavor, OptionMode, WipeTowerType};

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
}

/// Typed facts for the upstream `ConfigManipulation` GUI rules.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigRuleFacts {
    pub printer: PrinterRuleFacts,
    pub page: ConfigRulePage,
    pub mode: OptionMode,
    pub variant_index: i32,
    pub is_bbl_printer: bool,
}

impl ConfigRuleFacts {
    pub(crate) fn is_global_config(&self) -> bool {
        self.page == ConfigRulePage::Global
    }
}
