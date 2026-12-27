use super::{
    ArchiveLimits, PROJECT_SETTINGS_PATH, ProjectArchive, ProjectSettingsRaw, read_optional,
};
use crate::{
    ConfigOverrides, ConfigSubstitution, ProjectSettings, SliceError,
    options::{json_deserialize, registry::OptionValueKind},
    project::raw_settings::RawConfigValue,
};

mod defaults;
mod empty_vectors;

pub(crate) use defaults::{initialize_bbl_family_defaults, supply_wipe_tower_defaults};
pub(crate) use empty_vectors::{reject_empty_crash_slicing_vectors, reject_empty_slicing_vectors};

pub(super) fn saved_filament_limit(raw: &ProjectSettingsRaw) -> i32 {
    let count = match raw.get("filament_settings_id") {
        Some(RawConfigValue::List(ids)) => Some(ids.len()),
        Some(RawConfigValue::Text(wire)) => {
            match json_deserialize::decode(OptionValueKind::Strings, wire) {
                Ok(RawConfigValue::List(ids)) => Some(ids.len()),
                _ => None,
            }
        }
        _ => None,
    };
    count
        .and_then(|count| i32::try_from(count).ok())
        .unwrap_or(i32::MAX)
}

pub(crate) fn normalize_embedded(
    raw: &mut ProjectSettingsRaw,
    substitutions: &mut Vec<ConfigSubstitution>,
) {
    // Config.cpp:905-990 ignores non-string/non-array values. Legacy rewriting
    // precedes `set_deserialize_raw` substitutions (Config.cpp:596-617,654-676).
    let hybrid_support = matches!(raw.get("support_type"), Some(RawConfigValue::Text(kind))
        if kind == "hybrid(auto)");
    let (infill_first, keep_wall_sequence) = match raw.get("wall_infill_order") {
        Some(RawConfigValue::Text(order)) => (
            crate::options::legacy::handle_legacy_derived("wall_infill_order", order).is_some(),
            matches!(
                order.as_str(),
                "outer wall/inner wall/infill"
                    | "infill/outer wall/inner wall"
                    | "inner-outer-inner wall/infill"
            ),
        ),
        _ => (false, false),
    };
    let record_changes = (hybrid_support || infill_first)
        && raw.entries().any(|(key, value)| {
            key.eq_ignore_ascii_case("name")
                && matches!(value, RawConfigValue::Text(name) if name == "project_settings")
        });
    raw.drop_invalid_wire_scalars();
    raw.handle_legacy_load();
    substitutions.extend(raw.normalize_embedded_wire_substitutions());
    substitutions.sort_by(|left, right| left.key.cmp(&right.key));
    if raw.load_interrupted() {
        return;
    }

    // Config.cpp:989–995,1066–1070: the derived style overrides the loaded
    // value even when the document is not named project_settings.
    if hybrid_support {
        raw.insert(
            "support_style".to_owned(),
            RawConfigValue::Text("tree_hybrid".to_owned()),
        );
    }
    if record_changes {
        let keys = [
            (hybrid_support, "support_type"),
            (hybrid_support, "support_style"),
            (infill_first, "is_infill_first"),
        ];
        record_legacy_changes(
            raw,
            keys.into_iter()
                .filter_map(|(append, key)| append.then_some(key)),
            keep_wall_sequence,
        );
    }
}

// Config.cpp:1077–1147 updates the bound columns before preset refresh.
fn record_legacy_changes(
    raw: &mut ProjectSettingsRaw,
    keys: impl IntoIterator<Item = &'static str>,
    keep_wall_sequence: bool,
) {
    const CHANGES: &str = "different_settings_to_system";
    const WALL_SEQUENCE: &str = "wall_sequence";
    let Some(mut columns) = embedded_strings(raw.get(CHANGES)) else {
        return;
    };
    if columns.is_empty() {
        let filament_count =
            embedded_strings(raw.get("filament_settings_id")).map_or(0, |ids| ids.len());
        columns.resize(filament_count + 2, String::new());
    }
    if !keep_wall_sequence {
        for column in &mut columns {
            if let Some(start) = column.find(WALL_SEQUENCE) {
                let end = start + WALL_SEQUENCE.len();
                let separator = usize::from(column.as_bytes().get(end) == Some(&b';'));
                column.replace_range(start..end + separator, "");
            }
        }
    }
    let process = &mut columns[0];
    let original = crate::options::unescape_strings_cstyle(process).unwrap_or_default();
    for key in keys {
        if original.iter().any(|existing| existing == key) {
            continue;
        }
        if !process.is_empty() {
            process.push(';');
        }
        process.push_str(key);
    }
    raw.insert_strings(CHANGES, &columns);
}

fn embedded_strings(value: Option<&RawConfigValue>) -> Option<Vec<String>> {
    match value {
        Some(RawConfigValue::Text(wire)) => crate::options::unescape_strings_cstyle(wire).ok(),
        Some(RawConfigValue::List(values)) => values
            .iter()
            .map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        None => Some(Vec::new()),
        _ => None,
    }
}

pub(super) fn resolve(
    project_settings_raw: ProjectSettingsRaw,
    overrides: &ConfigOverrides,
    retained_defaults: Option<crate::profiles::RetainedConnectionFields>,
) -> Result<(ProjectSettingsRaw, ProjectSettings), SliceError> {
    let (sparse, _, settings) = resolve_parts(project_settings_raw, overrides, retained_defaults)?;
    Ok((sparse, settings))
}

/// Materialize embedded settings to the full raw map the typed settings were
/// built from, with no retained connection fields (the export load's
/// `RetainedConnectionFields::None` counterpart).
pub(crate) fn materialize_embedded(
    project_settings_raw: ProjectSettingsRaw,
    overrides: &ConfigOverrides,
) -> Result<(ProjectSettingsRaw, ProjectSettings), SliceError> {
    let (_, materialized, settings) = resolve_parts(project_settings_raw, overrides, None)?;
    Ok((materialized, settings))
}

fn resolve_parts(
    mut project_settings_raw: ProjectSettingsRaw,
    overrides: &ConfigOverrides,
    retained_defaults: Option<crate::profiles::RetainedConnectionFields>,
) -> Result<(ProjectSettingsRaw, ProjectSettingsRaw, ProjectSettings), SliceError> {
    // The retained preset lookup needs the actual key set (OrcaSlicer.cpp:2787–2792).
    // Completing an interrupted load here would hide the unvisited suffix.
    if let Some(connection_fields) = retained_defaults
        && !project_settings_raw.load_interrupted()
    {
        connection_fields.apply_defaults(&mut project_settings_raw)?;
    }
    // Overrides win over document values (`apply_only`, `Config.cpp:461`),
    // applied inside `materialize_with_overrides` after the clone completes
    // its defaults (upstream order, `OrcaSlicer.cpp:4168`).
    // Direct-load route: grow the returned raw the writers read
    // (`OrcaSlicer.cpp:3855-3862`), before the materialize clone completes
    // its defaults (old-flow order). The profile/GUI routes do not grow
    // here: their selection already sized the palette and matrix.
    project_settings_raw.grow_filament_colour_palette()?;
    let materialized_settings_raw =
        project_settings_raw.materialize_with_overrides(overrides, |raw| {
            // Same upstream deserializer semantics as preset documents: JSON
            // strings on vector-kind options deserialize through
            // `ConfigOptionVector::deserialize` (`Config.hpp:868-887`,
            // `ConfigOptionStrings::deserialize`, `Config.hpp:1153-1159`) — a
            // bare scalar is a single-element vector, an empty string an
            // empty one.
            raw.normalize_wire_vector_shapes().map_err(|error| {
                SliceError::InvalidInput(format!("invalid project settings JSON: {error}"))
            })?;
            // Caller overrides are a later serialized write (`Config.cpp:602`);
            // normalize their tokens without repeating an embedded-only load
            // pass.
            if !overrides.is_empty() {
                raw.handle_legacy_after_merge(overrides);
            }
            // The array branch of the same upstream load: joined string
            // arrays bind scalar options (`Config.cpp:945-1001`), so the
            // validation flat map and the typed builders see the bound
            // scalar, not the array.
            raw.normalize_scalar_arrays().map_err(|error| {
                SliceError::InvalidInput(format!("invalid project settings JSON: {error}"))
            })?;
            Ok(())
        })?;
    let mut materialized_settings_raw = materialized_settings_raw;
    ensure_filament_maps(&mut materialized_settings_raw, &project_settings_raw);
    let settings = crate::options::json_deserialize::with_overrides::
        deserialize_project_builder_with_overrides(
            materialized_settings_raw.clone().into_object(),
            overrides,
        )
    .map_err(|error| SliceError::InvalidInput(format!("invalid project settings JSON: {error}")))?
    .resolve();

    Ok((project_settings_raw, materialized_settings_raw, settings))
}

pub(super) fn read_project_settings(
    archive: &mut ProjectArchive<'_>,
) -> Result<Option<(ProjectSettingsRaw, Vec<ConfigSubstitution>)>, SliceError> {
    // bbs_3mf.cpp:2806-2810: a failed `load_from_json` records the error
    // and returns; the caller at :2042-2044 continues with the config as
    // it stands (empty here, completed from defaults downstream at
    // OrcaSlicer.cpp:4255-4256). The recorded error is only logged
    // upstream (`log_errors`, bbs_3mf.cpp:9579); it never fails the load.
    let Some(bytes) = read_optional(archive, PROJECT_SETTINGS_PATH)? else {
        return Ok(None);
    };
    match ProjectSettingsRaw::from_embedded_json(&bytes) {
        Ok(loaded) => Ok(Some(loaded)),
        Err(json_deserialize::EmbeddedLoadError::Refusal(message)) => {
            Err(SliceError::InvalidInput(message))
        }
        Err(error) => {
            let reason = format_embedded_parse_error(&bytes, &error);
            let mut raw = ProjectSettingsRaw::default();
            raw.set_embedded_parse_error(reason);
            Ok(Some((raw, Vec::new())))
        }
    }
}

fn format_embedded_parse_error(bytes: &[u8], error: &dyn std::fmt::Display) -> String {
    if bytes.trim_ascii() == b"{" {
        return "[json.exception.parse_error.101] parse error at line 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal".to_owned();
    }
    if let Some(reason) = unclosed_string_error(bytes) {
        return reason;
    }
    format!("[json.exception.parse_error.101] parse error: {error}")
}

/// Mirror `nlohmann::detail::lexer::scan_string` (`json.hpp`) for a JSON string
/// truncated at EOF: report 1-based line/column of EOF and the raw slice from
/// the opening quote to EOF.
fn unclosed_string_error(bytes: &[u8]) -> Option<String> {
    let mut in_string = false;
    let mut escaped = false;
    let mut string_start = 0usize;
    let mut line = 1usize;
    let mut column = 1usize;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else if byte == b'"' {
            in_string = true;
            string_start = index;
        }
    }
    if !in_string {
        return None;
    }
    let last_read = std::str::from_utf8(&bytes[string_start..]).ok()?;
    Some(format!(
        "[json.exception.parse_error.101] parse error at line {line}, column {column}: syntax error while parsing value - invalid string: missing closing quote; last read: '{last_read}'"
    ))
}

/// Read embedded project settings for paths that use the saved-export
/// settings fallback rather than the full project loader. A missing member
/// takes the same empty-config path as `load_project_from_archive`.
pub(crate) fn read_embedded_project_settings(
    input: &[u8],
) -> Result<ProjectSettingsRaw, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let mut raw = read_project_settings(&mut archive)?.unwrap_or_default().0;
    if super::is_bbl_family_archive(input)? {
        initialize_bbl_family_defaults(&mut raw);
    }
    Ok(raw)
}

/// `PresetBundle::set_num_filaments` (`PresetBundle.cpp:4349-4358`): the
/// project maps follow the saved filament count even when the archive omitted
/// them, filling each new slot with its registered project default.
pub(crate) fn ensure_filament_maps(raw: &mut ProjectSettingsRaw, source: &ProjectSettingsRaw) {
    let count = raw.decoded_vector_len("filament_settings_id");
    if count == 0 {
        return;
    }
    for (key, fill) in [
        ("filament_map", "1"),
        ("filament_nozzle_map", "0"),
        ("filament_volume_map", "0"),
    ] {
        let mut values = if source.contains_key(key) {
            match raw.get(key) {
                Some(RawConfigValue::List(values)) => values
                    .iter()
                    .filter_map(|value| match value {
                        RawConfigValue::Text(text) => Some(text.clone()),
                        RawConfigValue::Number(number) => Some(number.to_string()),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                Some(RawConfigValue::Text(token)) => token
                    .split([';', ','])
                    .map(|value| value.trim().to_owned())
                    .filter(|value| !value.is_empty())
                    .collect(),
                None => Vec::new(),
                _ => continue,
            }
        } else {
            Vec::new()
        };
        values.resize(count, fill.to_owned());
        raw.insert_strings(key, &values);
    }
}
