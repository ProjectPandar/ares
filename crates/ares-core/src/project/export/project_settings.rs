use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, ser::PrettyFormatter};

use crate::options::{
    canonical_point, canonical_point_group, canonical_scalar_point, flush_matrix, format_number,
    json_deserialize::decode,
};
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

#[path = "project_settings/embedded.rs"]
mod embedded;
pub(super) use embedded::write_embedded;

pub(super) fn write_secure(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Result<Vec<u8>, SliceError> {
    let mut raw = raw.clone();
    erase_private_print_host_fields(&mut raw);
    // The GUI's save_to_json rebuilds the manifest through the capability
    // resolver it always installs and erases it when no reference resolves
    // (Config.cpp:1596-1601). An attached plugin's manifest stays (ARD-0112).
    if let Some(RawConfigValue::List(references)) = raw.get("plugins")
        && references
            .iter()
            .all(|reference| matches!(reference, RawConfigValue::Text(text) if text.is_empty()))
    {
        raw.remove("plugins");
    }
    write_raw(&raw, false)
}

pub(crate) fn erase_private_print_host_fields(raw: &mut ProjectSettingsRaw) {
    // PresetBundle::full_config_secure (PresetBundle.cpp:5470–5482).
    for key in [
        "print_host",
        "print_host_webui",
        "printhost_apikey",
        "printhost_cafile",
        "printhost_user",
        "printhost_password",
        "printhost_port",
    ] {
        raw.remove(key);
    }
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

pub(super) fn unsliced_stl_settings(
    project: &crate::Project,
    uptodate: bool,
    overrides: &crate::ConfigOverrides,
) -> Result<ProjectSettingsRaw, SliceError> {
    let mut raw = project.documents().project_settings_raw.clone();
    let count = project.cli_filament_count();
    complete_preset_groups(&mut raw, count);
    if uptodate {
        raw.resize_refreshed_self_index(count);
    }
    if count == 0 {
        return Ok(raw);
    }

    let mut settings = project.settings().clone();
    if let Some(grown) = flush_matrix::prepare_palette(&mut settings, &raw)? {
        raw.insert_strings(
            "filament_colour",
            &settings.filament.gcode.filament_colour.0,
        );
        // Serialize the registered singleton when no CLI map was supplied.
        if !overrides.contains_key("filament_map") {
            raw.remove("filament_map");
        }
        let context =
            flush_matrix::PreparationContext::capture(&ProjectSettingsRaw::default(), overrides)?;
        flush_matrix::rebuild_matrix(&mut settings, &raw, &context, overrides, grown)?;
        let matrix = settings
            .project
            .print
            .flush_volumes_matrix
            .0
            .into_iter()
            .map(format_number)
            .collect::<Vec<_>>();
        raw.insert_strings("flush_volumes_matrix", &matrix);
        let multiplier = settings
            .project
            .print
            .flush_multiplier
            .0
            .into_iter()
            .map(|value| format_number(value.0))
            .collect::<Vec<_>>();
        raw.insert_strings("flush_multiplier", &multiplier);
    }
    Ok(raw)
}

pub(super) fn complete_preset_groups(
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

pub(super) fn complete_print_compatible_printers(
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

pub(super) fn saved_settings(
    project: &crate::Project,
    preparation: &flush_matrix::PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<ProjectSettingsRaw, SliceError> {
    let mut raw = project.documents().project_settings_raw.clone();
    if project.settings().printer.remaining.printer_technology
        != crate::options::PrinterTechnology::Fff
    {
        return Err(deferred("expected an FFF machine"));
    }
    // OrcaSlicer.cpp:1824-1836 captures the original nozzle layout before
    // preset selection. Prepare the composed config (:3849-4023) before
    // normalizing it as a whole (:4226).
    let count = project.cli_filament_count();
    crate::project::settings_export::prepare_flush(
        project,
        &mut raw,
        preparation,
        overrides,
        count,
    )?;
    crate::options::project_fdm_normalization::normalize_fdm(&mut raw);
    complete_preset_groups(&mut raw, count);
    complete_print_compatible_printers(&mut raw, project.settings());
    Ok(raw)
}

fn is_fff(raw: &ProjectSettingsRaw) -> bool {
    raw.get("printer_technology")
        .and_then(RawConfigValue::token)
        .as_deref()
        == Some("FFF")
}

fn require_single_nozzle(raw: &ProjectSettingsRaw) -> Result<(), SliceError> {
    if !is_fff(raw)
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
        let value = match raw.get(def.key) {
            Some(value) => applied(def.key, def.kind, value.clone())?,
            None if sliced && saved_unset_retraction(def.key) => {
                Value::Array(vec![Value::String("nil".into())])
            }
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

fn full_print_config_default(key: &str) -> bool {
    // Host access lives in the device configuration; the deretract option
    // is registered as dynamic only (PrintConfig.cpp:6480–6483).
    !device_connection_field(key) && key != "deretract_speed_extruder_change"
}

fn device_connection_field(key: &str) -> bool {
    key.starts_with("printhost_") || matches!(key, "print_host" | "print_host_webui")
}

fn saved_unset_retraction(key: &str) -> bool {
    // PrintConfig.cpp:100–120 and Preset.cpp:1542–1555: per-filament
    // retraction overrides serialized as a nullable slot when not supplied.
    matches!(
        key,
        "filament_retract_after_wipe"
            | "filament_retract_length_toolchange"
            | "filament_retract_lift_above"
            | "filament_retract_lift_below"
            | "filament_retract_lift_enforce"
            | "filament_retract_restart_extra_toolchange"
    )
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
        _ if text.is_empty() || text == "nil" => text,
        OptionValueKind::Points => canonical_point(&text),
        OptionValueKind::PointsGroups => canonical_point_group(&text),
        OptionValueKind::Percent
        | OptionValueKind::Percents
        | OptionValueKind::PercentsNullable
            if text.parse::<f64>().is_ok() =>
        {
            format!("{text}%")
        }
        OptionValueKind::Point => canonical_scalar_point(&text).map_err(invalid)?,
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
