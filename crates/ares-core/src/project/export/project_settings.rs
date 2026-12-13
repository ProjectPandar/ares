use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, ser::PrettyFormatter};

use crate::options::{flush_matrix, format_number, json_deserialize::decode};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{
    LoadSettingsRequest, OptionValueKind, ProjectSettings, SliceError, option_definitions,
};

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

pub(super) fn write_embedded(
    mut raw: crate::project::raw_settings::ProjectSettingsRaw,
    bbl_family: bool,
    overrides: &crate::ConfigOverrides,
    object: &mut super::geometry::Object,
) -> Result<Vec<u8>, SliceError> {
    crate::project::load::normalize_embedded(&mut raw, &mut Vec::new());
    // OrcaSlicer.cpp:1893: the loaded filament count sizes the preset-group
    // columns (`:3204-3205`); an absent setting counts as zero slots.
    let filament_count = raw
        .get("filament_settings_id")
        .map_or(0, |value| match value {
            RawConfigValue::List(values) => values.len(),
            RawConfigValue::Text(wire) => {
                decode(OptionValueKind::Strings, wire).map_or(0, |decoded| decoded.len())
            }
            _ => 0,
        });
    let (mut materialized, typed) = crate::project::load::materialize_embedded(raw, overrides)?;
    if typed.printer.remaining.printer_technology != crate::options::PrinterTechnology::Fff
        || typed.project.print.nozzle_diameter.0.len() > 1
    {
        return Err(deferred("expected a single-nozzle FFF machine"));
    }
    if !materialized.contains_key("flush_volumes_matrix") {
        materialized.insert_strings(
            "flush_volumes_matrix",
            &typed
                .project
                .print
                .flush_volumes_matrix
                .0
                .iter()
                .copied()
                .map(format_number)
                .collect::<Vec<_>>(),
        );
    }
    complete_preset_groups(&mut materialized, filament_count);
    if !materialized.contains_key("print_compatible_printers") {
        materialized.insert_strings(
            "print_compatible_printers",
            &typed.project.preset.print_compatible_printers.0,
        );
    }
    if bbl_family && !materialized.contains_key("upward_compatible_machine") {
        materialized.insert_strings(
            "upward_compatible_machine",
            &typed.printer.remaining.upward_compatible_machine.0,
        );
    }
    if !bbl_family {
        center_object_on_plate(object, &typed);
    }
    write_raw(&materialized, false)
}

fn center_object_on_plate(object: &mut super::geometry::Object, typed: &ProjectSettings) {
    // Single-object arrange outcome: footprint centered on the plate
    // (`OrcaSlicer.cpp:5619` arrange block for a non-bbl first file).
    let area = &typed.printer.remaining.printable_area.0;
    let Some(first) = area.first() else { return };
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (first.x, first.x, first.y, first.y);
    for point in area {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    let (Some(instance), Some(part)) = (object.instances.first_mut(), object.parts.first()) else {
        return;
    };
    if part.mesh.vertices.is_empty() {
        return;
    }
    let matrix = instance.transform.as_matrix();
    let (mut world_min_x, mut world_max_x, mut world_min_y, mut world_max_y) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for vertex in &part.mesh.vertices {
        let [x, y, z] = vertex.map(f64::from);
        let world_x = matrix[0][0] * x + matrix[0][1] * y + matrix[0][2] * z + matrix[0][3];
        let world_y = matrix[1][0] * x + matrix[1][1] * y + matrix[1][2] * z + matrix[1][3];
        world_min_x = world_min_x.min(world_x);
        world_max_x = world_max_x.max(world_x);
        world_min_y = world_min_y.min(world_y);
        world_max_y = world_max_y.max(world_y);
    }
    let dx = (min_x + max_x) * 0.5 - (world_min_x + world_max_x) * 0.5;
    let dy = (min_y + max_y) * 0.5 - (world_min_y + world_max_y) * 0.5;
    instance.transform = instance
        .transform
        .pretranslated(crate::Point3d::new(dx, dy, 0.0));
}

pub(super) fn write_secure(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> Result<Vec<u8>, SliceError> {
    let mut raw = raw.clone();
    erase_private_print_host_fields(&mut raw);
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
    }
    Ok(raw)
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
