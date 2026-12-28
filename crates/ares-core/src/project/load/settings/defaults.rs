use crate::project::raw_settings::ProjectSettingsRaw;

/// `OrcaSlicer.cpp:1894-1899`: every BBL-family 3MF creates the missing
/// collection defaults right after `load_from_json`.
pub(crate) fn initialize_bbl_family_defaults(raw: &mut ProjectSettingsRaw) {
    for key in [
        "upward_compatible_machine",
        "print_compatible_printers",
        "different_settings_to_system",
    ] {
        if !raw.contains_key(key) {
            raw.insert_strings(key, &[]);
        }
    }
    if !raw.contains_key("printable_area") {
        let area = crate::options::json_deserialize::decode(
            crate::OptionValueKind::Points,
            "0x0,200x0,200x200,0x200",
        )
        .expect("registered printable_area default");
        raw.insert("printable_area".to_owned(), area);
    }
}

/// `OrcaSlicer.cpp:4252-4262`: `FullPrintConfig` supplies the wipe tower
/// anchors when the saved project did not carry them, before the recenter at
/// `:4624-4690` and before export writes.
pub(crate) fn supply_wipe_tower_defaults(raw: &mut ProjectSettingsRaw) {
    for key in ["wipe_tower_x", "wipe_tower_y"] {
        if raw.contains_key(key) {
            continue;
        }
        let definition = crate::option_definition(key).expect("wipe tower option definition");
        let value = crate::options::json_deserialize::decode(
            definition.kind,
            definition.default_wire_value,
        )
        .expect("wipe tower default");
        raw.insert(key.to_owned(), value);
    }
}
