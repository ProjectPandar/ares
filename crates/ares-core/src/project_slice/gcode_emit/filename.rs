use super::processor::time::short_duration as short_time;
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
// `{key}` strings (`Print.cpp:5943-5951`); the finished name uses
// `PrintStatistics::config` (`Print.cpp:5920-5940`). One renderer serves both.
pub(super) enum Statistics<'a> {
    Placeholders,
    Finished(FinishedStatistics<'a>),
}

pub(super) struct RenderInput<'a> {
    pub input_file: Option<&'a str>,
    pub source_filename: Option<&'a str>,
    pub default_extension: bool,
    pub fold: bool,
}

pub(super) struct FinishedStatistics<'a> {
    pub totals: &'a crate::PrintStatistics,
    pub normal_time: f64,
    pub tower: (f64, f64),
    pub initial_tool: usize,
    pub initial_no_support: usize,
    pub total_toolchanges: usize,
}

pub(super) fn placeholder_name(
    start: &FileStart<'_>,
    state: &EmitState,
    input_file: &str,
) -> Result<String, String> {
    render(
        start,
        state,
        RenderInput {
            input_file: Some(input_file),
            source_filename: None,
            default_extension: false,
            fold: false,
        },
        Statistics::Placeholders,
    )
}

pub(super) fn render(
    start: &FileStart<'_>,
    state: &EmitState,
    input: RenderInput<'_>,
    statistics: Statistics<'_>,
) -> Result<String, String> {
    let mut config = base_config(start, state)?;
    let mut base = placeholders::insert_object_placeholders(
        &mut config,
        &start.traversal.project,
        input.input_file,
    );
    if let Some(source) = input.source_filename.filter(|name| is_saved_project(name)) {
        base = file_stem(source).to_owned();
        config.insert("input_filename", Value::String(format!("{base}.gcode")));
        config.insert("input_filename_base", Value::String(base.clone()));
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
    render_template(
        &mut config,
        &mut template::ExportContext::new(start.traversal),
        TemplateRequest {
            format,
            base,
            default_extension: input.default_extension,
            fold: input.fold,
        },
        statistics,
    )
}

struct TemplateRequest<'a> {
    format: &'a str,
    base: String,
    default_extension: bool,
    fold: bool,
}

fn render_template(
    config: &mut value::Config,
    context: &mut template::ExportContext,
    request: TemplateRequest<'_>,
    statistics: Statistics<'_>,
) -> Result<String, String> {
    match statistics {
        Statistics::Placeholders => insert_placeholder_statistics(config),
        Statistics::Finished(stats) => insert_finished_statistics(config, stats),
    }
    let mut rendered = if request.format.is_empty() {
        format!("{}.gcode", request.base)
    } else {
        template::render(request.format, config, context).map_err(|reason| {
            format!("Processing of the filename_format template failed.\n{reason}")
        })?
    };
    if request.default_extension {
        rendered = with_default_extension(rendered);
    }
    if request.fold {
        rendered = crate::options::search::fold_utf8_to_ascii(&rendered);
    }
    Ok(rendered)
}

fn insert_placeholder_statistics(config: &mut value::Config) {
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
}

fn insert_finished_statistics(config: &mut value::Config, stats: FinishedStatistics<'_>) {
    let FinishedStatistics {
        totals: statistics,
        normal_time,
        tower,
        initial_tool,
        initial_no_support,
        total_toolchanges,
    } = stats;
    let time = short_time(normal_time);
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
}

fn is_saved_project(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("3mf"))
}

fn file_stem(name: &str) -> &str {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn config(base: &str, filament: &str, layer_height: &str) -> value::Config {
        let mut config = value::Config::default();
        config.insert("input_filename_base", Value::String(base.to_owned()));
        config.insert("input_filename", Value::String(format!("{base}.gcode")));
        config.insert(
            "filament_type",
            Value::List(vec![Value::String(filament.to_owned())]),
        );
        config.insert("layer_height", Value::String(layer_height.to_owned()));
        config
    }

    fn name(
        base: &str,
        filament: &str,
        layer_height: &str,
        format: &str,
        normal_time: f64,
    ) -> String {
        let mut config = config(base, filament, layer_height);
        let statistics = FinishedStatistics {
            totals: &crate::PrintStatistics::default(),
            normal_time,
            tower: (0.0, 0.0),
            initial_tool: 0,
            initial_no_support: 0,
            total_toolchanges: 0,
        };
        let mut context = template::ExportContext::default();
        render_template(
            &mut config,
            &mut context,
            TemplateRequest {
                format,
                base: base.to_owned(),
                default_extension: true,
                fold: true,
            },
            Statistics::Finished(statistics),
        )
        .unwrap()
    }

    #[test]
    fn window_runs_render_the_expected_finished_names() {
        assert_eq!(
            name(
                "测试_grüße",
                "PLA",
                "0.2",
                "{input_filename_base}_{filament_type[0]}_{print_time}.gcode",
                631.0
            ),
            "测试_grusse_PLA_10m31s.gcode"
        );
        assert_eq!(
            name(
                "kobra-0.4",
                "PLA",
                "0.16",
                "{input_filename_base}_{filament_type[0]}_{layer_height}_{print_time}.gcode",
                418.0
            ),
            "kobra-0.4_PLA_0.16_6m58s.gcode"
        );
        assert_eq!(
            name(
                "cube10",
                "PLA",
                "0.2",
                "{input_filename_base}_{filament_type[0]}_{print_time}.gcode",
                681.0
            ),
            "cube10_PLA_11m21s.gcode"
        );
        assert_eq!(
            sliced_name("测试_grusse_PLA_10m31s.gcode"),
            "测试_grusse_PLA_10m31s.gcode.3mf"
        );
    }
}
