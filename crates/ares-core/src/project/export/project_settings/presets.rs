use crate::project::raw_settings::RawConfigValue;

pub(in crate::project::export) fn resize_flush_vectors(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    filament_count: usize,
    extruder_count: usize,
) {
    if filament_count == 0 || extruder_count == 0 {
        return;
    }
    let matrix_len = filament_count * filament_count * extruder_count;
    let mut matrix = raw
        .get("flush_volumes_matrix")
        .map(raw_tokens)
        .unwrap_or_default();
    matrix.resize(matrix_len, "0".to_owned());
    raw.insert_strings("flush_volumes_matrix", &matrix);
    let mut multiplier = raw
        .get("flush_multiplier")
        .map(raw_tokens)
        .unwrap_or_else(|| {
            vec![
                crate::option_definition("flush_multiplier")
                    .map_or_else(|| "1".to_owned(), |def| def.default_wire_value.to_owned()),
            ]
        });
    multiplier.resize(extruder_count, "1".to_owned());
    raw.insert_strings("flush_multiplier", &multiplier);
}

fn raw_tokens(value: &RawConfigValue) -> Vec<String> {
    match value {
        RawConfigValue::List(items) => items
            .iter()
            .map(|item| item.token().unwrap_or_default())
            .collect(),
        RawConfigValue::Text(token) => crate::options::unescape_strings_cstyle(token)
            .unwrap_or_else(|_| token.split(';').map(str::to_owned).collect()),
        _ => Vec::new(),
    }
}

pub(in crate::project::export) fn complete_preset_groups(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    filament_count: usize,
) {
    // OrcaSlicer.cpp:3202–3206 grows or truncates the process, filament and
    // machine columns in place; existing entries survive only while they fit.
    for key in ["inherits_group", "different_settings_to_system"] {
        let mut columns = match raw.get(key) {
            Some(value @ (RawConfigValue::List(_) | RawConfigValue::Text(_))) => raw_tokens(value),
            Some(_) => continue,
            None => Vec::new(),
        };
        columns.resize(filament_count + 2, String::new());
        raw.insert_strings(key, &columns);
    }
}

pub(in crate::project::export) fn complete_print_compatible_printers(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    settings: &crate::ProjectSettings,
) {
    // OrcaSlicer.cpp:3344 creates the list even when no process supplies it.
    if !raw.contains_key("print_compatible_printers") {
        raw.insert_strings(
            "print_compatible_printers",
            &settings.project.preset.print_compatible_printers.0,
        );
    }
}
