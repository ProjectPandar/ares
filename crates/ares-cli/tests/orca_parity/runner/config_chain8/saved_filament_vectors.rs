use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Map, Value, json};

use crate::runner::repo_root;

use super::{OrcaRunner, support::fixture_root};

const CONFIG_PATH: &str = "Metadata/project_settings.config";
const MODEL_SETTINGS_PATH: &str = "Metadata/model_settings.config";
const TRACKED_KEYS: &[&str] = &[
    "filament_settings_id",
    "filament_ids",
    "filament_map_mode",
    "filament_map",
    "filament_map_2",
    "filament_nozzle_map",
    "filament_volume_map",
];

fn patch_3mf(
    source: &Path,
    output: &Path,
    mutate_config: impl FnOnce(&mut Map<String, Value>),
    plate_map_mode: Option<&str>,
) {
    let bytes = fs::read(source).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let mut mutate_config = Some(mutate_config);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == CONFIG_PATH {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let mut value: Value = serde_json::from_str(&text).unwrap();
            (mutate_config.take().unwrap())(value.as_object_mut().unwrap());
            writer.start_file(name, options).unwrap();
            writer
                .write_all(&serde_json::to_vec_pretty(&value).unwrap())
                .unwrap();
        } else if name == MODEL_SETTINGS_PATH
            && let Some(mode) = plate_map_mode
        {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let updated = replace_plate_map_mode(&xml, mode);
            writer.start_file(name, options).unwrap();
            writer.write_all(updated.as_bytes()).unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    let out_bytes = writer.finish().unwrap().into_inner();
    fs::write(output, out_bytes).unwrap();
}

fn replace_plate_map_mode(xml: &str, mode: &str) -> String {
    let filtered = xml
        .lines()
        .filter(|line| {
            !line.contains("key=\"filament_maps\"")
                && !line.contains("key=\"filament_volume_maps\"")
                && !line.contains("key=\"filament_map_mode\"")
        })
        .collect::<Vec<_>>()
        .join("\n");
    filtered.replacen(
        "</plate>",
        &format!("    <metadata key=\"filament_map_mode\" value=\"{mode}\"/>\n  </plate>"),
        1,
    )
}

fn expand_filament_arrays(cfg: &mut Map<String, Value>, count: usize) {
    const KEEP_NON_FILAMENT: &[&str] = &[
        "printable_area",
        "extruder_colour",
        "extruder_offset",
        "nozzle_diameter",
        "flush_multiplier",
        "flush_volumes_matrix",
        "flush_volumes_vector",
        "different_settings_to_system",
        "inherits_group",
        "upward_compatible_machine",
        "print_compatible_printers",
        "compatible_printers",
        "extruder_type",
        "nozzle_volume_type",
        "nozzle_type",
        "nozzle_hrc",
        "extruder_max_nozzle_count",
        "extruder_nozzle_stats",
        "extruder_variant_list",
        "printer_extruder_id",
        "printer_extruder_variant",
        "print_extruder_id",
        "print_extruder_variant",
        "filament_extruder_variant",
        "filament_self_index",
        "retraction_length",
        "retraction_speed",
        "deretraction_speed",
        "z_hop",
        "z_hop_types",
        "retract_lift_enforce",
        "retract_before_wipe",
        "retract_length_toolchange",
        "retract_restart_extra",
        "retract_restart_extra_toolchange",
        "retract_when_changing_layer",
        "wipe",
        "wipe_distance",
        "machine_max_acceleration_x",
        "machine_max_acceleration_y",
        "machine_max_acceleration_z",
        "machine_max_acceleration_e",
        "machine_max_acceleration_extruding",
        "machine_max_acceleration_retracting",
        "machine_max_acceleration_travel",
        "machine_max_jerk_x",
        "machine_max_jerk_y",
        "machine_max_jerk_z",
        "machine_max_jerk_e",
        "machine_max_speed_x",
        "machine_max_speed_y",
        "machine_max_speed_z",
        "machine_max_speed_e",
        "min_layer_height",
        "max_layer_height",
        "retraction_minimum_travel",
        "travel_slope",
        "long_retractions_when_cut",
        "retraction_distances_when_cut",
        "machine_load_filament_time",
        "machine_unload_filament_time",
        "extruder_temp_max",
        "bed_exclude_area",
        "head_wrap_detect_zone",
        "printer_notes",
        "nozzle_height",
        "extruder_clearance_max_radius",
        "extruder_clearance_height_to_rod",
        "extruder_clearance_height_to_lid",
    ];
    let orig_len = cfg
        .get("filament_colour")
        .and_then(Value::as_array)
        .map_or(1, Vec::len);
    let keys: Vec<String> = cfg.keys().cloned().collect();
    for key in keys {
        if KEEP_NON_FILAMENT.contains(&key.as_str()) {
            continue;
        }
        if let Some(items) = cfg.get_mut(&key).and_then(Value::as_array_mut)
            && items.len() == orig_len
            && let Some(first) = items.first().cloned()
        {
            *items = vec![first; count];
        }
    }
    let mult_len = cfg
        .get("flush_multiplier")
        .and_then(Value::as_array)
        .map_or(1, Vec::len);
    cfg.insert(
        "flush_volumes_matrix".to_owned(),
        Value::Array(vec![json!("0"); count * count * mult_len]),
    );
    cfg.insert(
        "flush_volumes_vector".to_owned(),
        Value::Array(vec![json!("140"); count * 2]),
    );
}

fn slice_config_keys(bin: &Path, input: &Path, outdir: &Path) -> BTreeMap<String, String> {
    fs::create_dir_all(outdir).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(outdir)
            .args(["--slice", "1", "--outputdir"])
            .arg(outdir)
            .arg(input),
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{bin:?} failed on {input:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let gcode = fs::read_to_string(outdir.join("plate_1.gcode")).unwrap();
    let mut found = BTreeMap::new();
    for line in gcode.lines() {
        if let Some(body) = line.strip_prefix("; ")
            && let Some((key, val)) = body.split_once(" = ")
            && TRACKED_KEYS.contains(&key)
        {
            found.insert(key.to_owned(), val.to_owned());
        }
    }
    found
}

fn compare_case(
    runner: &OrcaRunner,
    (root, label): (&Path, &str),
    (fixture, plate_map_mode): (&str, Option<&str>),
    mutate_config: impl FnOnce(&mut Map<String, Value>),
) {
    let dir = root.join(label);
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("input.3mf");
    patch_3mf(
        &repo_root().join(fixture),
        &input,
        mutate_config,
        plate_map_mode,
    );
    let native = slice_config_keys(runner.bin(), &input, &dir.join("native"));
    let ares = slice_config_keys(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &input,
        &dir.join("ares"),
    );
    assert_eq!(ares, native, "{label}: {dir:?}");
}

fn configure_refresh_slots(
    cfg: &mut Map<String, Value>,
    ids: Option<Value>,
    refreshed_slots: &[usize],
) {
    expand_filament_arrays(cfg, 3);
    let sys = cfg["filament_settings_id"][0].as_str().unwrap().to_owned();
    let names: Vec<Value> = (0..3)
        .map(|slot| {
            let name = if refreshed_slots.contains(&slot) {
                sys.clone()
            } else {
                format!("Custom{slot}")
            };
            json!(name)
        })
        .collect();
    cfg.insert("filament_settings_id".to_owned(), Value::Array(names));
    cfg.insert(
        "different_settings_to_system".to_owned(),
        json!(["", "", "", "", ""]),
    );
    let ig = cfg["inherits_group"].as_array().unwrap().clone();
    let mut new_ig = vec![ig[0].clone()];
    for slot in 0..3 {
        let entry = if refreshed_slots.contains(&slot) {
            sys.as_str()
        } else {
            ""
        };
        new_ig.push(json!(entry));
    }
    new_ig.push(ig.last().cloned().unwrap_or_else(|| json!("")));
    cfg.insert("inherits_group".to_owned(), Value::Array(new_ig));
    match ids {
        Some(value) => {
            cfg.insert("filament_ids".to_owned(), value);
        }
        None => {
            cfg.remove("filament_ids");
        }
    }
}

#[test]
fn saved_short_filament_ids_extend_on_system_refresh_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("saved-filament-ids");
    let fixture = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
    for (label, ids, refreshed_slots) in [
        (
            "all-refreshed",
            Some(json!(["GFB99", "GFA00"])),
            &[0usize, 1, 2][..],
        ),
        (
            "middle-refreshed-front-fill",
            Some(json!(["GFB99", "GFA00"])),
            &[1],
        ),
        ("none-refreshed", Some(json!(["GFB99", "GFA00"])), &[]),
        ("absent-ids-all-refreshed", None, &[0, 1, 2]),
    ] {
        compare_case(&runner, (&root, label), (fixture, None), |cfg| {
            configure_refresh_slots(cfg, ids, refreshed_slots);
        });
    }
}

#[test]
fn saved_short_nozzle_and_volume_maps_extend_on_mixed_multi_extruder_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("saved-nozzle-volume-maps");
    compare_case(
        &runner,
        (&root, "bbl-dual-extruder-mixed-manual"),
        (
            "tests/parity/h2c-static-flush-mixed-slot/active-mixed.3mf",
            Some("Manual"),
        ),
        |cfg| {
            cfg.insert("extruder_max_nozzle_count".to_owned(), json!(["1", "1"]));
            cfg.remove("extruder_nozzle_stats");
            cfg.insert("filament_map_mode".to_owned(), json!("Manual"));
            cfg.insert("filament_map".to_owned(), json!(["1", "2", "1"]));
            cfg.insert("filament_ids".to_owned(), json!(["GFB99", "GFA00"]));
            cfg.insert("filament_nozzle_map".to_owned(), json!(["1"]));
            cfg.insert("filament_volume_map".to_owned(), json!(["0"]));
        },
    );
    for (label, mode) in [
        ("non-bbl-dual-mixed-auto", "Auto For Flush"),
        ("non-bbl-dual-mixed-manual", "Manual"),
    ] {
        compare_case(
            &runner,
            (&root, label),
            (
                "tests/parity/acceleration-jerk-variants/endpoint-contact.3mf",
                Some(mode),
            ),
            |cfg| {
                expand_filament_arrays(cfg, 3);
                cfg.insert(
                    "filament_colour".to_owned(),
                    json!(["#00AE42", "#000000", "#FFFFFF"]),
                );
                cfg.insert("filament_is_mixed".to_owned(), json!(["0", "0", "1"]));
                cfg.insert(
                    "filament_mixed_components".to_owned(),
                    json!(["", "", "1:50,2:50"]),
                );
                cfg.insert(
                    "filament_mixed_sublayer_ratios".to_owned(),
                    json!(["", "", ""]),
                );
                cfg.insert("filament_mixed_gradient".to_owned(), json!(["0", "0", "0"]));
                cfg.insert(
                    "filament_mixed_gradient_range".to_owned(),
                    json!(["", "", ""]),
                );
                cfg.insert(
                    "filament_mixed_gradient_curve".to_owned(),
                    json!(["", "", ""]),
                );
                cfg.insert(
                    "filament_mixed_gradient_per_part".to_owned(),
                    json!(["0", "0", "0"]),
                );
                cfg.insert("filament_map_mode".to_owned(), json!(mode));
                cfg.insert("filament_map".to_owned(), json!(["1", "2", "1"]));
                cfg.insert("filament_ids".to_owned(), json!(["GFB99", "GFA00"]));
                cfg.insert("filament_nozzle_map".to_owned(), json!(["1"]));
                cfg.insert("filament_volume_map".to_owned(), json!(["0"]));
            },
        );
    }
}
