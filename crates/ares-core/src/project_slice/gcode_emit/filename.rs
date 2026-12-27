use super::{file_start::FileStart, motion::EmitState, placeholders, template, value::Value};

// Print.cpp:5651–5699 and PrintBase.cpp:37–103 overlay the filename inputs
// on the print's placeholder parser before the G-code statistics are known.
pub(super) fn render(
    start: &FileStart<'_>,
    state: &EmitState,
    input_file: &str,
) -> Result<String, String> {
    let traversal = start.traversal;
    let settings = &traversal.resolved.views.full;
    let mut config = super::value::Config::default();
    super::value::insert_full_print_config(
        &mut config,
        settings,
        &traversal.project.documents().project_settings_raw,
    )
    .map_err(|error| error.to_string())?;
    placeholders::timestamp::insert(&mut config, start.metadata);
    for (target, source) in [
        ("print_preset", "print_settings_id"),
        ("filament_preset", "filament_settings_id"),
        ("printer_preset", "printer_settings_id"),
    ] {
        if let Some(value) = config.get(source).cloned() {
            config.insert(target, value);
        }
    }
    let title = traversal.project.documents().model_metadata.get("Title");
    config.insert(
        "model_name",
        Value::String(title.cloned().unwrap_or_default()),
    );
    config.insert(
        "version",
        Value::String(crate::ORCA_SLICER_COMPATIBILITY_VERSION.into()),
    );
    let project = &traversal.project;
    let plate = project.current_plate_index();
    config.insert(
        "plate_name",
        Value::String(project.current_plate_name().to_owned()),
    );
    config.insert("plate_number", Value::String(format!("{:02}", plate + 1)));
    let count = settings.project.print.nozzle_diameter.0.len() as i64;
    config.insert("num_filaments", Value::Integer(count));
    config.insert("num_extruders", Value::Integer(count));
    let filament = state
        .extruders
        .ids()
        .iter()
        .min()
        .and_then(|&id| settings.project.preset.filament_settings_id.0.get(id))
        .map(|name| name.split_once('@').map_or(name.as_str(), |(base, _)| base))
        .unwrap_or_default();
    config.insert("filament_name", Value::String(filament.to_owned()));

    let base = placeholders::insert_object_placeholders(&mut config, project, Some(input_file));

    // PrintStatistics::placeholders (Print.cpp:5848–5856).
    for key in [
        "print_time",
        "normal_print_time",
        "silent_print_time",
        "used_filament",
        "extruded_volume",
        "extruded_volume_total",
        "total_cost",
        "total_weight",
        "extruded_weight_total",
        "initial_tool",
        "initial_extruder",
        "initial_no_support_extruder",
        "total_toolchanges",
        "total_wipe_tower_cost",
        "total_wipe_tower_filament",
    ] {
        config.insert(key, Value::String(format!("{{{key}}}")));
    }
    let format = &settings.process.print.filename_format.0;
    if format.is_empty() {
        return Ok(format!("{base}.gcode"));
    }
    template::render(
        format,
        &mut config,
        &mut template::ExportContext::new(traversal),
    )
    .map_err(|reason| format!("Processing of the filename_format template failed.\n{reason}"))
}
