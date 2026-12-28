// `OrcaSlicer.cpp:668–669`: filament members require their own merge branch.
pub(super) const GCODES_KEY_SET: [&str; 12] = [
    "machine_start_gcode",
    "machine_end_gcode",
    "machine_pause_gcode",
    "change_filament_gcode",
    "before_layer_change_gcode",
    "layer_change_gcode",
    "template_custom_gcode",
    "printing_by_object_gcode",
    "time_lapse_gcode",
    "wrapping_detection_gcode",
    "filament_start_gcode",
    "filament_end_gcode",
];
pub(super) const MACHINE_GCODES: &[&str] = GCODES_KEY_SET.split_at(10).0;

pub(crate) fn is_gcode_key(key: &str) -> bool {
    GCODES_KEY_SET.contains(&key)
}

pub(crate) fn bookkeeping(key: &str) -> bool {
    matches!(
        key,
        "inherits"
            | "compatible_printers"
            | "compatible_prints"
            | "compatible_printers_condition"
            | "compatible_prints_condition"
            | "print_settings_id"
            | "printer_settings_id"
    )
}

pub(crate) fn connection(key: &str) -> bool {
    matches!(
        key,
        "print_host"
            | "print_host_webui"
            | "printhost_apikey"
            | "printhost_cafile"
            | "printhost_user"
            | "printhost_password"
            | "printhost_port"
    )
}
