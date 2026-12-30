use super::processor::time::short_duration;
use super::value::{self, Value};
use super::{file_start::FileStart, motion::EmitState, placeholders, template};

// Print.cpp:5651–5699 and PrintBase.cpp:37–103 overlay the filename inputs
// on the print's placeholder parser.
fn base_config(start: &FileStart<'_>, state: &EmitState) -> Result<value::Config, String> {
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
            state.filament_map_layers,
        ),
    )
    .map_err(|error| error.to_string())?;
    state.initial_filaments.insert(&mut config);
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
    Ok(config)
}

// Before G-code finalization, `PrintStatistics::placeholders` supplies literal
// `{key}` strings (`Print.cpp:5943-5951`).
pub(super) fn render(
    start: &FileStart<'_>,
    state: &EmitState,
    input_file: &str,
) -> Result<String, String> {
    let mut config = base_config(start, state)?;
    let base = placeholders::insert_object_placeholders(
        &mut config,
        &start.traversal.project,
        Some(input_file),
    );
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
    let format = &start
        .traversal
        .resolved
        .views
        .full
        .process
        .print
        .filename_format
        .0;
    if format.is_empty() {
        return Ok(format!("{base}.gcode"));
    }
    template::render(
        format,
        &mut config,
        &mut template::ExportContext::new(start.traversal),
    )
    .map_err(|reason| format!("Processing of the filename_format template failed.\n{reason}"))
}

pub(super) struct FinishedStatistics<'a> {
    pub(super) totals: &'a crate::PrintStatistics,
    pub(super) normal_time: f64,
    pub(super) tower: (f64, f64),
    pub(super) initial_tool: usize,
    pub(super) initial_no_support: usize,
    pub(super) total_toolchanges: usize,
}

/// The finished `Print::output_filename` and the GUI `fold_utf8_to_ascii`
/// (`Plater.cpp:19590,19697`), with `PrintStatistics::config` values
/// (`Print.cpp:5920-5940`) in place of the placeholders.
pub(super) fn render_finished(
    start: &FileStart<'_>,
    state: &EmitState,
    stats: FinishedStatistics<'_>,
    source_filename: &str,
) -> Result<String, String> {
    let FinishedStatistics {
        totals: statistics,
        normal_time,
        tower,
        initial_tool,
        initial_no_support,
        total_toolchanges,
    } = stats;
    let mut config = base_config(start, state)?;
    let mut base =
        placeholders::insert_object_placeholders(&mut config, &start.traversal.project, None);
    let file = source_filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(source_filename);
    let source_base = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if !source_base.is_empty() {
        base = source_base.to_owned();
        config.insert("input_filename", Value::String(format!("{base}.gcode")));
        config.insert("input_filename_base", Value::String(base.clone()));
    }
    let time = short_duration(normal_time);
    config.insert("print_time", Value::String(time.clone()));
    config.insert("normal_print_time", Value::String(time));
    config.insert("silent_print_time", Value::String("0s".to_owned()));
    config.insert(
        "used_filament",
        Value::number(statistics.total_used_filament / 1000.0),
    );
    config.insert(
        "extruded_volume",
        Value::number(statistics.total_extruded_volume),
    );
    config.insert(
        "extruded_volume_total",
        Value::number(statistics.total_extruded_volume),
    );
    config.insert("total_cost", Value::number(statistics.total_cost));
    config.insert("total_weight", Value::number(statistics.total_weight));
    config.insert(
        "extruded_weight_total",
        Value::number(statistics.total_weight),
    );
    config.insert("total_wipe_tower_cost", Value::number(tower.1));
    config.insert("total_wipe_tower_filament", Value::number(tower.0));
    config.insert("initial_tool", Value::Integer(initial_tool as i64));
    config.insert("initial_extruder", Value::Integer(initial_tool as i64));
    config.insert(
        "initial_no_support_tool",
        Value::Integer(initial_no_support as i64),
    );
    config.insert(
        "initial_no_support_extruder",
        Value::Integer(initial_no_support as i64),
    );
    config.insert(
        "total_toolchanges",
        Value::Integer(total_toolchanges as i64),
    );
    let format = &start
        .traversal
        .resolved
        .views
        .full
        .process
        .print
        .filename_format
        .0;
    let rendered = if format.is_empty() {
        format!("{base}.gcode")
    } else {
        template::render(
            format,
            &mut config,
            &mut template::ExportContext::new(start.traversal),
        )
        .map_err(|reason| format!("Processing of the filename_format template failed.\n{reason}"))?
    };
    let rendered = with_default_extension(rendered);
    Ok(crate::options::search::fold_utf8_to_ascii(&rendered))
}

fn with_default_extension(name: String) -> String {
    if name.ends_with('/') || name.ends_with('\\') {
        return format!("{name}.gcode");
    }
    if std::path::Path::new(&name).extension().is_none() {
        return format!("{name}.gcode");
    }
    name
}

pub(super) fn sliced_name(gcode_filename: &str) -> String {
    let mut path = std::path::Path::new(gcode_filename).to_path_buf();
    path.set_extension("gcode.3mf");
    path.to_string_lossy().into_owned()
}
