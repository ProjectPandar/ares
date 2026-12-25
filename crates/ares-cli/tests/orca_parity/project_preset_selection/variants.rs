use serde_json::{Value, json};

use super::{input, support::Case};

const STANDARD: &str = "Direct Drive Standard";
const HIGH_FLOW: &str = "Direct Drive High Flow";
const BOWDEN: &str = "Bowden";
const STRIDE1_KEYS: [(&str, &str); 3] = [
    ("Printer", "retraction_length"),
    ("Process", "inner_wall_speed"),
    ("Filament", "filament_flow_ratio"),
];

#[derive(Clone, Copy, Debug)]
enum Layout {
    Equal,
    Reordered,
    Larger,
    Smaller,
}

#[tokio::test]
async fn protected_machine_limits_restore_normal_silent_pairs_by_variant() {
    mapped_limits(
        "selection-mapped-pairs",
        json!(["Direct Drive High Flow", "Direct Drive Standard"]),
        json!(["1", "1"]),
        json!(["11", "22", "33", "44"]),
        "33,44,11,22",
    )
    .await;
}

#[tokio::test]
async fn protected_child_layout_larger_than_parent_is_not_truncated() {
    mapped_limits(
        "selection-child-layout",
        json!(["Direct Drive Standard", "Direct Drive High Flow", "Bowden"]),
        json!(["1", "1", "2"]),
        json!(["11", "22", "33", "44", "55", "66"]),
        "11,22,33,44,55,66",
    )
    .await;
}

#[tokio::test]
async fn printer_variant_2_keys_match_native_for_equal_layout() {
    for key in ares_core::printer_options_with_variant_2() {
        check_key("Printer", key, Layout::Equal).await;
    }
}

#[tokio::test]
async fn printer_variant_2_keys_match_native_for_reordered_layout() {
    for key in ares_core::printer_options_with_variant_2() {
        check_key("Printer", key, Layout::Reordered).await;
    }
}

#[tokio::test]
async fn printer_variant_2_keys_match_native_for_larger_child_layout() {
    for key in ares_core::printer_options_with_variant_2() {
        check_key("Printer", key, Layout::Larger).await;
    }
}

#[tokio::test]
async fn printer_variant_2_keys_match_native_for_smaller_child_layout() {
    for key in ares_core::printer_options_with_variant_2() {
        check_key("Printer", key, Layout::Smaller).await;
    }
}

#[tokio::test]
async fn stride_1_keys_match_native_for_equal_layout() {
    for (kind, key) in STRIDE1_KEYS {
        check_key(kind, key, Layout::Equal).await;
    }
}

#[tokio::test]
async fn stride_1_keys_match_native_for_reordered_layout() {
    for (kind, key) in STRIDE1_KEYS {
        check_key(kind, key, Layout::Reordered).await;
    }
}

#[tokio::test]
async fn stride_1_keys_match_native_for_larger_child_layout() {
    for (kind, key) in STRIDE1_KEYS {
        check_key(kind, key, Layout::Larger).await;
    }
}

#[tokio::test]
async fn stride_1_keys_match_native_for_smaller_child_layout() {
    for (kind, key) in STRIDE1_KEYS {
        check_key(kind, key, Layout::Smaller).await;
    }
}

async fn check_key(kind: &str, key: &str, layout: Layout) {
    let stride = if ares_core::printer_options_with_variant_2().contains(&key) {
        2
    } else {
        1
    };
    let (parent_variants, parent_ids) = (
        vec![STANDARD, HIGH_FLOW],
        if stride == 2 {
            vec!["1", "1"]
        } else {
            vec!["1", "2"]
        },
    );
    let (child_variants, child_ids) = match layout {
        Layout::Equal => (parent_variants.clone(), parent_ids.clone()),
        Layout::Reordered => {
            let mut variants = parent_variants.clone();
            variants.reverse();
            let mut ids = parent_ids.clone();
            ids.reverse();
            (variants, ids)
        }
        Layout::Larger => (
            vec![STANDARD, HIGH_FLOW, BOWDEN],
            if stride == 2 {
                vec!["1", "1", "2"]
            } else {
                vec!["1", "2", "3"]
            },
        ),
        Layout::Smaller => (vec![STANDARD], vec!["1"]),
    };
    let parent_values: Vec<String> = (0..parent_variants.len() * stride)
        .map(|index| (100 + index * 10).to_string())
        .collect();
    let child_values: Vec<String> = (0..child_variants.len() * stride)
        .map(|index| (11 + index * 11).to_string())
        .collect();
    let label = format!("variant-{kind}-{key}-{layout:?}")
        .to_lowercase()
        .replace('_', "-");
    let (variant_key, id_key) = match kind {
        "Printer" => ("printer_extruder_variant", "printer_extruder_id"),
        "Process" => ("print_extruder_variant", "print_extruder_id"),
        "Filament" => ("filament_extruder_variant", "filament_self_index"),
        _ => unreachable!(),
    };
    let mut parent_machine = json!({
        "type": "machine", "name": "Parent Printer", "from": "user", "version": "02.05.00.00", "instantiation": "true",
        "printer_extruder_id": parent_ids, "printer_extruder_variant": [STANDARD, HIGH_FLOW],
        "machine_max_speed_x": ["100", "200", "300", "400"], "nozzle_diameter": ["0.4"]
    });
    let mut system = Vec::new();
    match kind {
        "Printer" => {
            parent_machine[key] = json!(parent_values);
            system.push(parent_machine);
        }
        "Process" => {
            system.push(parent_machine);
            system.push(json!({
                "type": "process", "name": "Parent Process", "from": "user", "version": "02.05.00.00", "instantiation": "true",
                "print_extruder_id": parent_ids,
                "print_extruder_variant": [STANDARD, HIGH_FLOW],
                key: parent_values
            }));
        }
        "Filament" => {
            system.push(parent_machine);
            system.push(json!({
                "type": "filament", "name": "Parent Filament", "from": "user", "version": "02.05.00.00", "instantiation": "true",
                "filament_id": "ParentFilament",
                "filament_self_index": parent_ids,
                "filament_extruder_variant": [STANDARD, HIGH_FLOW],
                key: parent_values
            }));
            system.push(json!({
                "type": "process", "name": "Parent Process", "from": "user", "version": "02.05.00.00", "instantiation": "true",
                "print_extruder_id": ["1", "2"], "print_extruder_variant": [STANDARD, HIGH_FLOW],
                "inner_wall_speed": ["100", "200"]
            }));
        }
        _ => unreachable!(),
    }
    let catalog = input::catalog(&[], &system);
    let mut settings = input::settings("Missing Process", "0.2");
    settings["inherits_group"] = match kind {
        "Printer" => json!(["", "", "Parent Printer"]),
        "Process" => json!(["Parent Process", "", "Parent Printer"]),
        "Filament" => json!(["Parent Process", "Parent Filament", "Parent Printer"]),
        _ => unreachable!(),
    };
    settings["different_settings_to_system"] = match kind {
        "Printer" => json!(["", "", format!("{key};{id_key};{variant_key}")]),
        "Process" => json!([format!("{key};{id_key};{variant_key}"), "", ""]),
        "Filament" => json!(["", format!("{key};{id_key};{variant_key}"), ""]),
        _ => unreachable!(),
    };
    settings[variant_key] = json!(child_variants);
    settings[id_key] = json!(child_ids);
    settings[key] = json!(child_values);
    if kind == "Filament" {
        settings["filament_settings_id"] = json!(["Missing Filament"]);
        settings["filament_ids"] = json!(["fixture-filament"]);
    }
    let Some(case) = Case::with_catalog(&label, settings, catalog) else {
        return;
    };
    let native = &case.native["projects"][0]["result"];
    let collection = match kind {
        "Printer" => "printer",
        "Process" => "process",
        "Filament" => "filament",
        _ => unreachable!(),
    };
    let native_config = &native[collection]["edited"]["config"][key];
    assert!(
        native[collection]["dirty"].as_bool().unwrap(),
        "{label} native dirty"
    );
    let native_serialized = native_config["serialized"].as_str().unwrap();
    let expected: Vec<String> = native_serialized.split(',').map(str::to_owned).collect();
    case.write(
        "native-premise.json",
        &json!({"passed": true, "serialized": native_serialized, "values": expected}),
    );
    let view = case
        .api()
        .await
        .unwrap_or_else(|error| panic!("{label}: {error}"));
    assert_eq!(
        view["preset_selection"][collection]["edited"]["config"][key],
        json!(expected),
        "{label} native {native_serialized}"
    );
}

async fn mapped_limits(label: &str, variants: Value, ids: Value, limits: Value, expected: &str) {
    let parent = json!({
        "type": "machine", "name": "Parent Printer", "from": "user", "version": "02.05.00.00", "instantiation": "true",
        "printer_extruder_id": ["1", "1"], "printer_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow"],
        "machine_max_speed_x": ["100", "200", "300", "400"], "nozzle_diameter": ["0.4"]
    });
    let mut settings = input::settings("Missing Process", "0.2");
    settings["inherits_group"] = json!(["", "", "Parent Printer"]);
    settings["printer_extruder_id"] = ids;
    settings["printer_extruder_variant"] = variants;
    settings["machine_max_speed_x"] = limits;
    settings["different_settings_to_system"] = json!([
        "",
        "",
        "machine_max_speed_x;printer_extruder_id;printer_extruder_variant"
    ]);
    let Some(case) = Case::with_catalog(label, settings, input::catalog(&[], &[parent])) else {
        return;
    };
    let native = &case.native["projects"][0]["result"]["printer"];
    assert_eq!(native["selected"]["name"], "Parent Printer");
    assert_eq!(native["dirty"], true);
    assert_eq!(
        native["edited"]["config"]["machine_max_speed_x"]["serialized"],
        expected
    );
    case.write(
        "native-premise.json",
        &json!({"passed": true, "machine_max_speed_x": expected}),
    );
    case.cli().await.unwrap();
    case.write("cli-premise.json", &json!({"passed": true}));
    let view = case
        .api()
        .await
        .expect("valid Always request must load the project");
    assert_eq!(
        view["preset_selection"]["printer"]["outcome"],
        "existing_edited"
    );
    assert_eq!(
        native["edited"]["config"]["machine_max_speed_x"]["type"],
        16_385
    );
    assert_eq!(
        view["preset_selection"]["printer"]["edited"]["config"]["machine_max_speed_x"],
        json!(expected.split(',').collect::<Vec<_>>())
    );
    assert_eq!(
        view["preset_selection"]["printer"]["edited"]["config"]["printer_extruder_variant"],
        json!(super::support::native_strings(
            &native["edited"]["config"]["printer_extruder_variant"]
        ))
    );
}
