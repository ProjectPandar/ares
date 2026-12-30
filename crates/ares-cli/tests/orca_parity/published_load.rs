//! Published 3MF comparison against the source-cut `published-load-actions`
//! probe (`PublishSettings.cpp:22-628`, `PresetBundle.cpp:6796-8082`).

use std::{fs, path::PathBuf, process::Command};

use ares_core::{
    ConfigOverrides, PublishedExtruderLayout, PublishedMaterialEntry, filter_published_config,
    normalize_filament_type, parse_published_metadata_pairs,
    parse_published_metadata_pairs_with_substitutions, publish_base_key,
    publish_filament_columns_config, publish_key_index, publish_match_variant, publish_mixed_keys,
    publish_normalize_material_entries, publish_resolved_column, publish_structural_keys,
    publishable_printer_keys, publishable_printer_retraction_options,
    publishable_printer_z_hop_options, resolve_published_extruder_slot,
};
use serde_json::{Map, Value, json};

pub(super) fn probe(request: &Value) -> Option<Value> {
    let binary = crate::native_environment::binary("ARES_ORCA_PUBLISHED_LOAD_BIN")?;
    let root = crate::native_environment::value("ARES_PARITY_ARTIFACT_ROOT")?;
    let root = PathBuf::from(root);
    fs::create_dir_all(&root).unwrap();
    let directory = tempfile::Builder::new()
        .prefix("published-load-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    let request_path = directory.join("request.json");
    fs::write(&request_path, serde_json::to_vec(request).unwrap()).unwrap();
    let output = Command::new(binary).arg(&request_path).output().unwrap();
    assert!(
        output.status.success(),
        "published-load probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .rev()
        .find(|line| line.starts_with('{'))
        .unwrap_or_else(|| panic!("published-load probe printed no JSON: {stdout}"));
    Some(serde_json::from_str(line).unwrap())
}

fn parse_ares(metadata: &Value) -> Value {
    let entries: Vec<(String, String)> = metadata
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), value.as_str().unwrap().to_owned()))
        .collect();
    let parsed = parse_published_metadata_pairs(&entries).unwrap_or_default();
    serde_json::to_value(parsed).unwrap()
}

#[test]
fn published_metadata_parse_matches_source_cut_loader() {
    let cases = [
        json!({
            "orca_published": "1",
            "orca_published_keys": "[\"layer_height\",\"wall_loops\"]",
            "orca_published_material_keys": "[{\"material\":{\"filament_type\":\"PLA\",\"filament_vendor\":\"Generic\",\"filament_id\":\"GFL99\",\"setting_id\":\"id\",\"name\":\"Generic PLA\"},\"slot\":0,\"keys\":[\"filament_retraction_length\"],\"full\":false,\"full_keys\":[],\"publish_type\":true,\"type\":\"PLA\",\"publish_color\":true,\"color\":\"#FF0000\"}]",
            "orca_published_extruder_layout": "{\"extruder_ids\":[1],\"variants\":[\"Direct Drive Standard\"],\"print_extruder_ids\":[1],\"print_variants\":[\"Direct Drive Standard\"]}",
            "orca_published_config": "layer_height = 0.28\nwall_loops = 4\nfilament_colour = #FF0000\nfilament_type = PLA\nfilament_vendor = Generic\nfilament_ids = GFL99\nfilament_diameter = 1.75\nfilament_self_index = 1\nfilament_extruder_variant = Direct Drive Standard\nfilament_retraction_length = 0.9\n"
        }),
        json!({
            "orca_published": "0",
            "orca_published_keys": "[\"layer_height\"]"
        }),
        json!({
            "orca_published": "1",
            "orca_published_keys": "{\"not\":\"array\"}",
            "orca_published_material_keys": "[1,{\"slot\":\"bad\"},{\"material\":\"bad\",\"slot\":2,\"keys\":[\"a\",3]}]",
            "orca_published_extruder_layout": "{\"extruder_ids\":[\"x\"],\"variants\":[\"Direct Drive Standard\"]}",
            "orca_published_config": "this is not ini\n"
        }),
        json!({
            "orca_published": "1",
            "orca_published_keys": "[\"layer_height\",3,\"wall_loops\"]",
            "orca_published_material_keys": "not json",
            "orca_published_extruder_layout": "{\"extruder_ids\":[1],\"variants\":[\"Direct Drive Standard\"],\"print_extruder_ids\":[\"bad\"],\"print_variants\":[]}",
            "orca_published_config": "layer_height = 0.31\nunknown_key = 1\n"
        }),
        json!({
            "orca_published": "1",
            "orca_published_config": "layer_height = 0.2\nlayer_height = 0.3\n"
        }),
        json!({
            "orca_published": "1",
            "orca_published_config": "layer_height = 0.2\n[section]\nwall_loops = 5\n"
        }),
        json!({
            "orca_published": "1",
            "orca_published_config": "layer_height = 0.2\nwall_loops = bad\nsparse_infill_density = 10%\n"
        }),
        json!({
            "orca_published": "1",
            "orca_published_config": "sparse_infill_pattern = nope\n"
        }),
        json!({
            "orca_published": "1",
            "orca_published_config": "enable_wipe_tower = 1\n"
        }),
        json!({"orca_published": "1", "orca_published_config": "post_process =\nlayer_height = 0.26\n"}),
        json!({"orca_published": "1", "orca_published_config": "filament_retraction_length = nil\nlayer_height = 0.27\n"}),
    ];
    for metadata in &cases {
        let Some(expected) = probe(&json!({"mode": "parse", "metadata": metadata})) else {
            return;
        };
        let actual = parse_ares(metadata);
        assert_eq!(actual, expected, "metadata parse: {metadata}");
    }
}
#[test]
fn published_metadata_reports_config_substitutions() {
    let entries = vec![
        ("orca_published", "1"),
        (
            "orca_published_config",
            "sparse_infill_pattern = nope\nlayer_height = 0.25\n",
        ),
    ];
    let (parsed, substitutions) = parse_published_metadata_pairs_with_substitutions(&entries);
    assert!(parsed.is_some());
    assert_eq!(substitutions.len(), 1);
    assert_eq!(substitutions[0].key, "sparse_infill_pattern");
    assert_eq!(substitutions[0].old_value, "nope");
    assert_eq!(substitutions[0].new_value, "crosshatch");
}

#[test]
fn published_key_sets_and_helpers_match_source() {
    let types = ["PLA", "PLA High Speed", "PA-CF", "Unknown Type", "PETG-CF"];
    let keys = [
        "retraction_length#2",
        "layer_height",
        "x#abc",
        "x#",
        "x#1000001",
        "filament_colour",
    ];
    let Some(expected) = probe(&json!({"mode": "keys", "types": types, "keys": keys})) else {
        return;
    };
    let mut classes = Map::new();
    let mut printer_options = Vec::new();
    for definition in ares_core::option_definitions() {
        let key = definition.key;
        let printer = ares_core::is_printer_option_key(key);
        if printer {
            printer_options.push(key);
        }
        classes.insert(
            key.to_owned(),
            json!({
                "structural": publish_structural_keys().contains(&key),
                "publishable": publishable_printer_keys().contains(&key),
                "mixed": publish_mixed_keys().contains(&key),
                "printer": printer
            }),
        );
    }
    printer_options.sort_unstable();
    let mut expected_printer_options = expected["printer_options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    expected_printer_options.sort_unstable();
    expected_printer_options.dedup();
    assert_eq!(
        json!(printer_options),
        json!(expected_printer_options),
        "Preset::printer_options()"
    );
    let actual = json!({
        "structural": publish_structural_keys(),
        "mixed": publish_mixed_keys(),
        "printer_keys": publishable_printer_keys(),
        "classes": classes,
        "retraction": publishable_printer_retraction_options().iter().map(|option| json!({"key": option.key, "icon": option.icon})).collect::<Vec<_>>(),
        "z_hop": publishable_printer_z_hop_options().iter().map(|option| json!({"key": option.key, "icon": option.icon})).collect::<Vec<_>>(),
        "types": types.iter().map(|value| normalize_filament_type(value)).collect::<Vec<_>>(),
        "bases": keys.iter().map(|key| publish_base_key(key)).collect::<Vec<_>>(),
        "indices": keys.iter().map(|key| publish_key_index(key).map_or(-1, |index| index as i64)).collect::<Vec<_>>(),
    });
    assert_eq!(actual["structural"], expected["structural"]);
    assert_eq!(actual["mixed"], expected["mixed"]);
    assert_eq!(actual["printer_keys"], expected["printer_keys"]);
    assert_eq!(actual["classes"], expected["classes"]);
    assert_eq!(actual["retraction"], expected["retraction"]);
    assert_eq!(actual["z_hop"], expected["z_hop"]);
    assert_eq!(actual["types"], expected["types"]);
    assert_eq!(actual["bases"], expected["bases"]);
    assert_eq!(actual["indices"], expected["indices"]);
}

#[test]
fn published_variant_columns_and_layout_match_source() {
    let config = json!({
        "filament_diameter": ["1.75", "1.75"],
        "filament_colour": ["#FF0000", "#00FF00"],
        "filament_self_index": ["1", "1", "2"],
        "filament_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow", "Direct Drive Standard"],
        "filament_map": ["1", "1"],
        "filament_volume_map": ["0", "0"],
        "extruder_type": ["Direct Drive"],
        "nozzle_volume_type": ["High Flow"],
        "filament_retraction_length": ["0.9", "1.0", "1.2"]
    });
    let request = json!({
        "mode": "variant",
        "config": config,
        "slots": [0, 1],
        "matches": [
            {"slot": 0, "variant": "Direct Drive High Flow"},
            {"variant": "Direct Drive High Flow"},
            {"slot": 1, "variant": "Direct Drive High Flow"}
        ]
    });
    let Some(expected) = probe(&request) else {
        return;
    };
    let config: ConfigOverrides = serde_json::from_value(config).unwrap();
    let columns = vec![
        publish_filament_columns_config(&config, 0),
        publish_filament_columns_config(&config, 1),
    ];
    let resolved = [0usize, 1]
        .iter()
        .map(|slot| {
            let value = publish_resolved_column(&config, *slot);
            json!({
                "file_column": value.file_column,
                "exact": value.exact,
                "required_variant": value.required_variant,
                "used_variant": value.used_variant,
            })
        })
        .collect::<Vec<_>>();
    let matches = vec![
        publish_match_variant(&config, Some(0), "Direct Drive High Flow"),
        publish_match_variant(&config, None, "Direct Drive High Flow"),
        publish_match_variant(&config, Some(1), "Direct Drive High Flow"),
    ];
    let actual = json!({"columns": columns, "resolved": resolved, "matches": matches});
    assert_eq!(actual, expected);

    for (label, printer_nozzle, volume_map, filament_count) in [
        ("hybrid-0", "Hybrid", "0", 1),
        ("hybrid-1", "Hybrid", "1", 1),
        ("hybrid-2", "Hybrid", "2", 1),
        ("hybrid-3", "Hybrid", "3", 1),
        ("hybrid-5", "Hybrid", "5", 1),
        ("hybrid-6", "Hybrid", "6", 1),
        ("high-flow-0", "High Flow", "0", 1),
        ("short-map", "Hybrid", "1", 2),
    ] {
        let variants = [
            "Direct Drive Standard",
            "Direct Drive High Flow",
            "Direct Drive TPU High Flow",
            "Direct Drive E3D High Flow",
            "Direct Drive Extra High Flow",
        ];
        let config = json!({
            "filament_colour": vec!["#FF0000"; filament_count],
            "filament_diameter": vec!["1.75"; filament_count],
            "filament_self_index": vec!["1"; variants.len()],
            "filament_extruder_variant": variants,
            "filament_map": vec!["1"; filament_count],
            "filament_volume_map": [volume_map],
            "extruder_type": ["Direct Drive"],
            "nozzle_volume_type": [printer_nozzle]
        });
        let request = json!({
            "mode": "variant",
            "config": config,
            "slots": [0],
            "matches": []
        });
        let Some(expected) = probe(&request) else {
            return;
        };
        let parsed: ConfigOverrides = serde_json::from_value(config).unwrap();
        let value = publish_resolved_column(&parsed, 0);
        let actual = json!([{
            "file_column": value.file_column,
            "exact": value.exact,
            "required_variant": value.required_variant,
            "used_variant": value.used_variant,
        }]);
        assert_eq!(actual, expected["resolved"], "{label}");
    }

    let author = json!({"extruder_ids": [1, 1], "variants": ["Direct Drive Standard", "Direct Drive High Flow"]});
    let printer = json!({
        "nozzle_diameter": ["0.4", "0.4"],
        "extruder_type": ["Direct Drive", "Direct Drive"],
        "printer_extruder_id": ["1", "2"],
        "printer_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow"]
    });
    let project = json!({"nozzle_volume_type": ["Standard", "High Flow"]});
    let request = json!({
        "mode": "layout",
        "author": author,
        "author_index": 1,
        "receiver_printer": printer,
        "receiver_project": project,
        "receiver_target": printer
    });
    let Some(expected) = probe(&request) else {
        return;
    };
    let author: PublishedExtruderLayout = serde_json::from_value(author).unwrap();
    let printer: ConfigOverrides = serde_json::from_value(printer).unwrap();
    let project: ConfigOverrides = serde_json::from_value(project).unwrap();
    let slot = resolve_published_extruder_slot(&author, 1, &printer, &project);
    assert_eq!(json!({"slot": slot}), expected);
}

#[test]
fn published_filter_and_masking_match_source() {
    let full = json!({
        "layer_height": "0.28",
        "wiping_volumes_extruders": ["140", "150"],
        "post_process": ["script-a", "script-b"],
        "retraction_length": ["1.2", "1.3"],
        "filament_colour": ["#FF0000", "#00FF00"],
        "filament_type": ["PLA", "PETG"],
        "filament_vendor": ["Generic", "Generic"],
        "filament_ids": ["GFL99", "GFT99"],
        "filament_diameter": ["1.75", "1.75"],
        "filament_self_index": ["1", "2"],
        "filament_extruder_variant": ["Direct Drive Standard", "Direct Drive Standard"],
        "filament_retraction_length": ["0.9", "1.2"],
        "filament_multi_colour": ["", ""],
        "filament_colour_type": ["1", "1"],
        "filament_settings_id": ["My Filament", "My Filament"],
        "extruder_type": ["Direct Drive", "Direct Drive"],
        "nozzle_volume_type": ["Standard", "Standard"],
        "filament_map": ["1", "1"],
        "filament_volume_map": ["0", "0"],
        "print_settings_id": "",
        "wipe_tower_x": ["10"],
        "wipe_tower_y": ["20"],
        "wipe_tower_rotation_angle": "0",
        "sparse_infill_density": "20%",
        "machine_start_gcode": "G28"
    });
    let materials = json!([
        {
            "filament_type": "PLA",
            "filament_vendor": "Generic",
            "filament_id": "GFL99",
            "setting_id": "",
            "preset_name": "Generic PLA",
            "slot": 0,
            "keys": ["filament_retraction_length", "filament_settings_id"],
            "full": false,
            "full_keys": [],
            "publish_type": true,
            "publish_type_value": "PLA",
            "publish_color": true,
            "color": "#FF0000"
        }
    ]);
    let request = json!({
        "mode": "filter",
        "full_config": full,
        "uncompacted": full,
        "published_keys": ["layer_height", "retraction_length#0", "machine_start_gcode", "print_settings_id"],
        "material_keys": materials
    });
    let Some(expected) = probe(&request) else {
        return;
    };
    let full: ConfigOverrides = serde_json::from_value(full).unwrap();
    let mut entries: Vec<PublishedMaterialEntry> = serde_json::from_value(materials).unwrap();
    let mut notices = Vec::new();
    publish_normalize_material_entries(&mut entries, &full, &mut notices);
    let filtered = filter_published_config(
        &full,
        &[
            "layer_height".to_owned(),
            "retraction_length#0".to_owned(),
            "machine_start_gcode".to_owned(),
            "print_settings_id".to_owned(),
        ],
        &entries,
    )
    .unwrap();
    let actual = json!({
        "filtered": filtered,
        "material_keys": serde_json::to_value(&entries).unwrap(),
        "notices": notices,
    });
    assert_eq!(actual, expected);
}
