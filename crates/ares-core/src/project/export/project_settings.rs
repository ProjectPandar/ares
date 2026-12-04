use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, ser::PrettyFormatter};

use crate::options::project_fdm_normalization::{FILAMENT_OVERRIDE_KEYS, normalize_fdm};
use crate::options::{format_number, json_deserialize::decode};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{LoadSettingsRequest, OptionValueKind, SliceError, option_definitions};

use super::{BAMBU_VERSION, deferred, invalid};

pub(super) fn write(request: &LoadSettingsRequest<'_>) -> Result<Vec<u8>, SliceError> {
    require_complete_selection(request)?;
    let mut raw = crate::profiles::export_settings(request)?;
    require_single_nozzle(&raw)?;
    // The load-settings CLI resizes the flush table to the logical
    // filament count squared per nozzle (OrcaSlicer.cpp:3944–3945).
    raw.insert_strings("flush_volumes_matrix", &["0".into()]);
    complete_preset_groups(&mut raw, 1);
    // `CLI::run` overlays the dynamic config on `FullPrintConfig` and
    // applies it back (`OrcaSlicer.cpp:4252–4256`) before persisting JSON.
    write_raw(&raw, false)
}

pub(super) fn write_secure(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Result<Vec<u8>, SliceError> {
    let mut raw = raw.clone();
    // PresetBundle::full_config_secure (PresetBundle.cpp:5470–5482).
    for def in option_definitions()
        .iter()
        .filter(|def| device_connection_field(def.key))
    {
        raw.remove(def.key);
    }
    write_raw(&raw, false)
}

pub(crate) fn direct_stl_settings(
    project: &crate::Project,
) -> crate::project::raw_settings::ProjectSettingsRaw {
    let mut raw = project.documents().project_settings_raw.clone();
    let print = &project.settings().project.print;
    let count = project.cli_filament_count();
    if count != 0 && !raw.contains_key("flush_volumes_matrix") {
        // CLI resizes the table before computing transitions. For a single
        // filament, each nozzle contributes only its zero diagonal (OrcaSlicer.cpp:3944–3979).
        let matrix = if count == 1 {
            vec!["0".to_owned(); print.nozzle_diameter.0.len()]
        } else {
            print
                .flush_volumes_matrix
                .0
                .iter()
                .copied()
                .map(format_number)
                .collect()
        };
        raw.insert_strings("flush_volumes_matrix", &matrix);
    }
    complete_preset_groups(&mut raw, count);
    raw
}

fn complete_preset_groups(
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
    filament_count: usize,
) {
    // OrcaSlicer.cpp:3202–3206 allocates process, filament and machine columns.
    for key in ["inherits_group", "different_settings_to_system"] {
        if !raw.contains_key(key) {
            raw.insert_strings(key, &vec![String::new(); filament_count + 2]);
        }
    }
}

pub(super) fn require_complete_selection(
    request: &LoadSettingsRequest<'_>,
) -> Result<(), SliceError> {
    if request.settings.len() != 2 || request.filaments.len() != 1 {
        return Err(deferred(
            "expected one flattened machine, process, and filament preset",
        ));
    }
    Ok(())
}

pub(super) fn require_single_nozzle(raw: &ProjectSettingsRaw) -> Result<(), SliceError> {
    if raw
        .get("printer_technology")
        .and_then(RawConfigValue::token)
        .as_deref()
        != Some("FFF")
        || raw
            .get("nozzle_diameter")
            .is_some_and(|nozzles| nozzles.len() > 1)
    {
        return Err(deferred("expected a single-nozzle FFF machine"));
    }
    Ok(())
}

pub(super) fn write_raw(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
    sliced: bool,
) -> Result<Vec<u8>, SliceError> {
    let mut output = BTreeMap::new();
    for def in option_definitions() {
        if sliced && def.full_config_default && device_connection_field(def.key) {
            continue;
        }
        let value = match raw.get(def.key) {
            Some(value) => applied(def.key, def.kind, value.clone())?,

            None if def.full_config_default && full_print_config_default(def.key) => {
                from_token(def.kind, def.default_wire_value)?
            }
            None => continue,
        };
        output.insert(def.key, value);
    }
    for (key, value) in [
        ("from", "project"),
        ("name", "project_settings"),
        ("version", BAMBU_VERSION),
    ] {
        output.insert(key, Value::String(value.to_owned()));
    }
    let mut bytes = Vec::new();
    let mut ser =
        serde_json::Serializer::with_formatter(&mut bytes, PrettyFormatter::with_indent(b"\t"));
    output
        .serialize(&mut ser)
        .map_err(|err| invalid(err.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(crate) fn write_sliced_raw(
    raw: &ProjectSettingsRaw,
    filament_count: usize,
    used_filaments: usize,
) -> Result<Vec<u8>, SliceError> {
    let mut raw = raw.clone();
    for key in FILAMENT_OVERRIDE_KEYS {
        if !raw.contains_key(key) {
            raw.insert(
                key.to_owned(),
                RawConfigValue::List(vec![RawConfigValue::Null; filament_count]),
            );
        }
    }
    for def in option_definitions() {
        if def.full_config_default
            && full_print_config_default(def.key)
            && !raw.contains_key(def.key)
        {
            let value = decode(def.kind, def.default_wire_value).map_err(invalid)?;
            raw.insert(def.key.to_owned(), value);
        }
    }
    normalize_fdm(&mut raw, used_filaments);
    write_raw(&raw, true)
}

fn full_print_config_default(key: &str) -> bool {
    // Host access lives in the device configuration; the deretract option
    // is registered as dynamic only (PrintConfig.cpp:6480–6483).
    !device_connection_field(key) && key != "deretract_speed_extruder_change"
}

fn device_connection_field(key: &str) -> bool {
    key.starts_with("printhost_") || matches!(key, "print_host" | "print_host_webui")
}

fn applied(key: &str, kind: OptionValueKind, value: RawConfigValue) -> Result<Value, SliceError> {
    match (key, &value) {
        ("support_ironing_pattern", RawConfigValue::Text(s)) if s == "zig-zag" => {
            Ok(Value::String("rectilinear".to_owned()))
        }
        // Config.cpp:966 routes an empty JSON array through the empty-string
        // deserializer, where coFloats supplies a single zero.
        (_, RawConfigValue::List(values))
            if values.is_empty()
                && matches!(
                    kind,
                    OptionValueKind::Floats | OptionValueKind::FloatsNullable
                ) =>
        {
            Ok(Value::Array(vec![Value::String("0".to_owned())]))
        }
        _ => wire(kind, value),
    }
}

fn from_token(kind: OptionValueKind, token: &str) -> Result<Value, SliceError> {
    let value = decode(kind, token).map_err(invalid)?;
    wire(kind, value)
}

fn wire(kind: OptionValueKind, value: RawConfigValue) -> Result<Value, SliceError> {
    if let RawConfigValue::List(values) = value {
        return values
            .into_iter()
            .map(|value| wire_element(kind, value))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array);
    }
    if decoded_vector(kind) {
        let token = value
            .token()
            .ok_or_else(|| invalid("invalid project config vector"))?;
        let RawConfigValue::List(values) = decode(kind, &token).map_err(invalid)? else {
            return Err(invalid("invalid project config vector kind"));
        };
        return wire(kind, RawConfigValue::List(values));
    }
    wire_element(kind, value)
}

fn wire_element(kind: OptionValueKind, value: RawConfigValue) -> Result<Value, SliceError> {
    let text = match value {
        RawConfigValue::Text(text) => text,
        RawConfigValue::Flag(value) => u8::from(value).to_string(),
        RawConfigValue::Null => "nil".to_owned(),
        other => other
            .token()
            .ok_or_else(|| invalid("invalid project config value"))?,
    };
    if matches!(
        kind,
        OptionValueKind::Float | OptionValueKind::Floats | OptionValueKind::FloatsNullable
    ) && let Ok(value) = text.parse::<f64>()
    {
        return Ok(Value::String(format_number(value)));
    }
    Ok(Value::String(match kind {
        OptionValueKind::Percent
        | OptionValueKind::Percents
        | OptionValueKind::PercentsNullable
            if text.parse::<f64>().is_ok() =>
        {
            format!("{text}%")
        }
        OptionValueKind::Point => text.replace('x', ","),
        _ => text,
    }))
}

fn decoded_vector(kind: OptionValueKind) -> bool {
    use OptionValueKind::*;
    !matches!(
        kind,
        Float | FloatOrPercent | Percent | Int | Bool | Enum | String | Point
    )
}
