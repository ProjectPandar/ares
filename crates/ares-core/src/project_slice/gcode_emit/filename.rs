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
    let mut config = placeholders::base_config(
        traversal,
        start.metadata,
        (
            start.first_layer_bounds,
            state.first_layer_center,
            state.in_head_wrap_detect_zone,
        ),
        Some(&state.template_rng),
        (
            start.layer_count,
            state.writer_temperatures,
            state.initial_filaments.non_support(),
        ),
    )
    .map_err(|error| error.to_string())?;
    let project = &traversal.project;
    let docs = project.documents();
    let plate = project.current_plate_index();
    let plate_name = docs
        .model_settings
        .plates
        .get(plate)
        .and_then(|plate| plate.metadata.iter().find(|item| item.key == "plater_name"))
        .map(|item| item.value.clone())
        .unwrap_or_default();
    config.insert("plate_name", Value::String(plate_name));
    config.insert("plate_number", Value::String(format!("{:02}", plate + 1)));
    config.insert(
        "model_name",
        Value::String(
            docs.model_metadata
                .get("Title")
                .cloned()
                .unwrap_or_default(),
        ),
    );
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
    config.insert(
        "version",
        Value::String(crate::ORCA_SLICER_COMPATIBILITY_VERSION.to_owned()),
    );

    // PrintBase.cpp:37–75 uses the last printable instance's scale per object.
    let mut first_name = None;
    let mut instances = 0;
    let mut scales = Vec::new();
    for object in project.objects() {
        let mut printable = None;
        for instance in object
            .instances()
            .iter()
            .filter(|instance| instance.is_printable())
        {
            instances += 1;
            printable = Some(instance);
        }
        let Some(instance) = printable else { continue };
        first_name.get_or_insert(object.name());
        let [x, y, z] = crate::plater::transformation::scaling_factor(instance.transform())
            .map(|n| super::motion::format::ostream_with_precision(n * 100.0, 17));
        scales.push(Value::String(format!("x:{x}% y:{y}% z:{z}%")));
    }
    config.insert("num_objects", Value::Integer(scales.len() as i64));
    config.insert("num_instances", Value::Integer(instances));
    config.insert("scale", Value::List(scales));
    let first_name = first_name.unwrap_or_default();
    config.insert("first_object_name", Value::String(first_name.to_owned()));
    let name = if first_name.is_empty() {
        input_file
    } else {
        first_name
    };
    let file = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let base = file.rsplit_once('.').map_or(file, |(base, _)| base);
    config.insert("input_filename", Value::String(format!("{base}.gcode")));
    config.insert("input_filename_base", Value::String(base.to_owned()));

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
