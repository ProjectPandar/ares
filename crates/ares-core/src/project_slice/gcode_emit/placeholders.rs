mod bounds;
mod cut_retraction;
mod flush;
mod manual_nozzle;
mod retraction;
mod timestamp;
mod variant_params;
mod variants;
mod volumetric;

pub(super) use bounds::head_wrap_detect_zone;
pub(super) use cut_retraction::insert_aliases as refresh_filament_aliases;
pub(super) use variant_params::VariantPlaceholders;
pub(super) use volumetric::outer_wall_volumetric_speed;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::{
    GenerationMetadata, SliceError,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::value::{self, Value};

#[derive(Clone, Copy, Eq, PartialEq)]
struct CacheKey {
    timestamp: (u16, u8, u8, u8, u8, u8),
    first_layer_bounds: Option<(u64, u64, u64, u64)>,
    first_layer_center: Option<[u64; 2]>,
    in_head_wrap_detect_zone: bool,
    layer_count: usize,
    temperatures: (i32, i32),
    non_support: usize,
}

type CachedBase = (CacheKey, Arc<HashMap<String, Value>>);

#[derive(Default)]
pub(in crate::project_slice) struct PlaceholderCache {
    cached: Mutex<Option<CachedBase>>,
}

/// Placeholders available to every project G-code template (start, layer
/// change, end), mirroring the shared upstream placeholder parser state
/// (`GCode.cpp:2890-3060`). Template-specific values are added by callers.
pub(super) fn base_config(
    traversal: &PreparedPostClassicTraversal,
    metadata: GenerationMetadata,
    (first_layer_bounds, first_layer_center, in_head_wrap_detect_zone): (
        Option<super::footprint::FirstLayerBounds>,
        Option<[f64; 2]>,
        bool,
    ),
    rng: Option<&value::TemplateRng>,
    (layer_count, writer_temperatures, non_support): (
        usize,
        super::machine::WriterTemperatures,
        usize,
    ),
) -> Result<value::Config, SliceError> {
    let key = CacheKey {
        timestamp: metadata.timestamp(),
        first_layer_bounds: first_layer_bounds
            .map(|(a, b, c, d)| (a.to_bits(), b.to_bits(), c.to_bits(), d.to_bits())),
        first_layer_center: first_layer_center.map(|center| center.map(f64::to_bits)),
        in_head_wrap_detect_zone,
        layer_count,
        temperatures: (
            writer_temperatures.minimum_vitrification,
            writer_temperatures.overall_chamber,
        ),
        non_support,
    };
    if let Some((cached_key, base)) = traversal.placeholder_cache.cached.lock().unwrap().as_ref()
        && *cached_key == key
    {
        return Ok(value::Config::from_shared_base(
            Arc::clone(base),
            rng.cloned(),
        ));
    }
    let mut config =
        value::Config::from_block(traversal.config_block.as_deref().unwrap_or_default());
    config.insert_omitted_nullable(&traversal.resolved.views.full)?;
    manual_nozzle::insert_maps(&mut config, traversal.resolved.manual_nozzle_maps.as_ref());
    timestamp::insert(&mut config, metadata);
    insert_runtime_placeholders(&mut config, traversal, layer_count);
    config.insert(
        "min_vitrification_temperature",
        Value::Integer(i64::from(writer_temperatures.minimum_vitrification)),
    );
    config.insert(
        "overall_chamber_temperature",
        Value::Integer(i64::from(writer_temperatures.overall_chamber)),
    );
    for (names, tag) in super::processor::DEFERRED_PLACEHOLDERS {
        for &name in names {
            config.insert(name, Value::String(tag.to_owned()));
        }
    }
    config.insert("current_extruder", Value::Integer(0));
    config.insert("current_hotend", Value::Integer(-1));
    for (target, source) in [
        (
            "first_layer_temperature",
            "nozzle_temperature_initial_layer",
        ),
        ("print_preset", "print_settings_id"),
        ("filament_preset", "filament_settings_id"),
        ("printer_preset", "printer_settings_id"),
        ("physical_printer_preset", "printer_settings_id"),
    ] {
        if let Some(value) = config.get(source).cloned() {
            config.insert(target, value);
        }
    }
    // `max_print_height` is an INT placeholder upstream
    // (`GCode.cpp:3045`: `ConfigOptionInt(printable_height)`) — its
    // template arithmetic divides as integer division
    // (`PlaceholderParser.cpp:496-503`), e.g.
    // `{max_print_height / 2 + 10}` truncates.
    if let Some(height) = config
        .get("printable_height")
        .and_then(value::Value::as_number)
    {
        config.insert("max_print_height", value::Value::Integer(height as i64));
    }
    let initial_temperatures = &traversal
        .resolved
        .views
        .full
        .filament
        .print
        .nozzle_temperature_initial_layer
        .0;
    let first_layer_temperatures = value::Value::List(if initial_temperatures.is_empty() {
        vec![value::Value::Integer(i64::from(
            crate::options::vector_at::default_int("nozzle_temperature_initial_layer"),
        ))]
    } else {
        initial_temperatures
            .iter()
            .map(|value| value::Value::Integer(i64::from(value.0)))
            .collect()
    });
    config.insert("first_layer_temperature", first_layer_temperatures.clone());
    config.insert("nozzle_temperature_initial_layer", first_layer_temperatures);
    config.insert(
        "during_print_exhaust_fan_speed_num",
        Value::List(
            traversal
                .resolved
                .views
                .full
                .filament
                .print
                .during_print_exhaust_fan_speed
                .0
                .iter()
                .map(|percent| Value::Integer((f64::from(percent.0) / 100.0 * 255.0) as i64))
                .collect(),
        ),
    );
    flush::insert(&mut config, traversal);
    retraction::insert(&mut config, &traversal.resolved.views);
    insert_bed_temperature_placeholders(&mut config);
    bounds::insert_print_bed_bounds(&mut config);
    bounds::insert_first_layer_bounds(
        &mut config,
        first_layer_bounds,
        first_layer_center,
        traversal.project.plate_origin(),
    );
    volumetric::insert_outer_wall_volumetric_speed(&mut config, traversal, non_support)?;
    bounds::insert_adaptive_bed_mesh(&mut config);
    bounds::insert_head_wrap_detect_zone(&mut config, in_head_wrap_detect_zone);
    variants::remap_by_filament(&mut config, &traversal.resolved);
    let base = config.into_shared_map();
    *traversal.placeholder_cache.cached.lock().unwrap() = Some((key, Arc::clone(&base)));
    Ok(value::Config::from_shared_base(base, rng.cloned()))
}

// `layer_num`/`layer_z` belong to per-site DynamicConfig overlays only:
// GCode.cpp:783-784,853-854,1359-1360,3149,3476-3478,4636-4684,
// 5159-5160,5219-5220,6755 (plus set_extruder's filament overlays).
// Base-only renders such as machine_pause_gcode/template_custom_gcode
// (:4240/:4246) must reject those names.
fn insert_runtime_placeholders(
    config: &mut value::Config,
    traversal: &PreparedPostClassicTraversal,
    layer_count: usize,
) {
    for name in [
        "initial_tool",
        "initial_extruder",
        "initial_no_support_tool",
        "initial_no_support_extruder",
        "initial_no_support_hotend",
        "total_toolchanges",
        "current_object_idx",
    ] {
        config.insert(name, Value::Integer(0));
    }
    let filament_count = traversal.resolved.logical_filament_count.max(1);
    let extruder_count = config
        .get("nozzle_diameter")
        .map(|value| value.iter_list().count().max(1))
        .unwrap_or(1);
    let first = Value::List(
        (0..filament_count.max(extruder_count))
            .map(|index| Value::Integer((index.min(filament_count - 1)) as i64))
            .collect(),
    );
    for name in [
        "first_tools",
        "first_filaments",
        "first_non_support_tools",
        "first_non_support_filaments",
    ] {
        config.insert(name, first.clone());
    }
    config.insert("num_extruders", Value::Integer(extruder_count as i64));
    let used = crate::project_slice::extruders::collect_project_object_extruders(
        traversal.project.objects(),
        &traversal.resolved.objects,
        traversal.resolved.logical_filament_count,
    )
    .into_iter()
    .flatten()
    .collect::<std::collections::BTreeSet<_>>();
    let usage_len = config
        .get("filament_diameter")
        .map(|value| value.iter_list().count())
        .unwrap_or(0)
        .max(64);
    config.insert(
        "is_extruder_used",
        Value::List(
            (0..usage_len)
                .map(|index| Value::option_bool(used.contains(&index)))
                .collect(),
        ),
    );
    config.insert("has_wipe_tower", Value::option_bool(false));
    super::wipe_tower::insert_wait_position(config, None);
    config.insert(
        "plate_name",
        Value::String(traversal.project.current_plate_name().to_owned()),
    );
    // `Print.cpp:5693-5699`: sliced plate index plus one, zero-padded
    // to width two (`get_plate_index` is `Model::curr_plate_index`).
    config.insert(
        "plate_number",
        Value::String(format!(
            "{:02}",
            traversal.project.current_plate_index() + 1
        )),
    );
    config.insert("input_filename_base", Value::String(String::new()));
    insert_object_placeholders(config, &traversal.project, None);
    let model_name = config
        .get("first_object_name")
        .cloned()
        .unwrap_or_else(|| Value::String(String::new()));
    config.insert("model_name", model_name);
    config.insert("zhop", Value::number(0.0));
    cut_retraction::insert(config, &traversal.resolved.views.runtime_gcode);
    refresh_filament_aliases(config, 0, 0);
    config.insert(
        "position",
        Value::List(vec![
            Value::number(0.0),
            Value::number(0.0),
            Value::number(0.0),
        ]),
    );
    config.insert(
        "has_single_extruder_multi_material_priming",
        Value::option_bool(false),
    );
    config.insert("total_layer_count", Value::Integer(layer_count as i64));
    let max_print_z = traversal
        .objects
        .iter()
        .flat_map(|object| object.physical_layers().iter().map(|layer| layer.print_z))
        .fold(0.0, f64::max);
    // GCode.cpp:3962-3968: one shared integer-ceiling binding for all templates.
    config.insert("max_print_z", Value::Integer(max_print_z.ceil() as i64));
    if let Some(value) = config.get("initial_layer_print_height").cloned() {
        config.insert("first_layer_height", value);
    }
    if let Some(value) = config.get("nozzle_temperature").cloned() {
        config.insert("temperature", value);
    }
    let has_tpu = config
        .get("filament_type")
        .is_some_and(|value| value.iter_list().any(|item| item.as_string() == "TPU"));
    config.insert("has_tpu_in_first_layer", Value::option_bool(has_tpu));
    let all_bbl = config.get("filament_vendor").is_some_and(|value| {
        let mut vendors = value.iter_list();
        vendors.clone().next().is_some() && vendors.all(|vendor| vendor.as_string() == "Bambu Lab")
    });
    config.insert("is_all_bbl_filament", Value::option_bool(all_bbl));
    // `GCode.cpp:2729-2743,2871` + `ToolOrdering::cal_max_additional_fan`
    // (`ToolOrdering.cpp:983-996`): maximum `additional_cooling_fan_speed`
    // over the filaments used on any layer. Registered as a FLOAT
    // placeholder (upstream stores `float`).
    if let Some(value) = config.get("additional_cooling_fan_speed") {
        let max_fan = value
            .iter_list()
            .enumerate()
            .filter(|(index, _)| used.contains(index))
            .filter_map(|(_, item)| item.as_number())
            .fold(0.0_f64, f64::max);
        config.insert("max_additional_fan", Value::number(max_fan));
    }
}

/// Bed-type vector aliases (`GCode.cpp:3991-4003`). The scalar is installed
/// from the export-initial filament context by `InitialFilaments::insert`.
fn insert_bed_temperature_placeholders(config: &mut value::Config) {
    if let Some(value) = bed_type_first_layer_temperature(config) {
        config.insert("bed_temperature_initial_layer", value.clone());
        config.insert("first_layer_bed_temperature", value.clone());
    }
    if let Some(key) = bed_type_temperature_key(config)
        && let Some(value) = config.get(key).cloned()
    {
        config.insert("bed_temperature", value);
    }
}

fn bed_type_first_layer_temperature(config: &value::Config) -> Option<Value> {
    let bed_type = config
        .get("curr_bed_type")
        .map_or_else(|| "Cool Plate".to_owned(), |value| value.as_string());
    let key = crate::options::first_layer_bed_temperature_key_for(&bed_type)?;
    config.get(key).cloned()
}

fn bed_type_temperature_key(config: &value::Config) -> Option<&'static str> {
    let bed_type = config
        .get("curr_bed_type")
        .map_or_else(|| "Cool Plate".to_owned(), Value::as_string);
    crate::options::first_layer_bed_temperature_key_for(&bed_type)?.strip_suffix("_initial_layer")
}

/// `PrintBase::update_object_placeholders` (`PrintBase.cpp:37-76`), invoked by
/// `GCode::do_export` (`GCode.cpp:3588`) and `PrintBase::output_filename` (`:88`).
pub(super) fn insert_object_placeholders(
    config: &mut value::Config,
    project: &crate::project::Project,
    fallback_input_file: Option<&str>,
) -> String {
    let mut first_name = None;
    let mut input_file = None;
    let mut instances = 0_i64;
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
        if input_file.is_none() {
            let candidate = if object.name().is_empty() {
                object.source_model_path()
            } else {
                object.name()
            };
            if !candidate.is_empty() {
                input_file = Some(candidate);
            }
        }
        let [x, y, z] = crate::plater::transformation::scaling_factor(instance.transform())
            .map(|n| super::motion::format::ostream_with_precision(n * 100.0, 17));
        scales.push(Value::String(format!("x:{x}% y:{y}% z:{z}%")));
    }
    config.insert("num_objects", Value::Integer(scales.len() as i64));
    config.insert("num_instances", Value::Integer(instances));
    config.insert("scale", Value::List(scales));
    config.insert(
        "first_object_name",
        Value::String(first_name.unwrap_or_default().to_owned()),
    );
    let name = input_file.or(fallback_input_file).unwrap_or_default();
    if !name.is_empty() || fallback_input_file.is_some() {
        let file = name.rsplit('/').next().unwrap_or_default();
        let base = file.rsplit_once('.').map_or(file, |(base, _)| base);
        config.insert("input_filename", Value::String(format!("{base}.gcode")));
        config.insert("input_filename_base", Value::String(base.to_owned()));
        return base.to_owned();
    }
    String::new()
}
