use serde_json::json;

use super::{input, support::Case};

const STANDARD: &str = "Direct Drive Standard";
const HIGH_FLOW: &str = "Direct Drive High Flow";

#[tokio::test]
async fn stride2_list_length_normalization_matches_native() {
    for (label, variants, limits) in [
        ("equal-short", [STANDARD, HIGH_FLOW], vec!["11", "22"]),
        ("reordered-short", [HIGH_FLOW, STANDARD], vec!["11", "22"]),
        ("equal-single", [STANDARD, HIGH_FLOW], vec!["11"]),
        (
            "reordered-odd",
            [HIGH_FLOW, STANDARD],
            vec!["11", "22", "33"],
        ),
        ("equal-odd", [STANDARD, HIGH_FLOW], vec!["11", "22", "33"]),
        (
            "equal-long",
            [STANDARD, HIGH_FLOW],
            vec!["11", "22", "33", "44", "55", "66"],
        ),
        (
            "reordered-long",
            [HIGH_FLOW, STANDARD],
            vec!["11", "22", "33", "44", "55", "66"],
        ),
    ] {
        check(label, variants, limits).await;
    }
}

async fn check(label: &str, variants: [&str; 2], limits: Vec<&str>) {
    let parent = json!({
        "type": "machine", "name": "Parent Printer", "from": "user", "version": "02.05.00.00", "instantiation": "true",
        "printer_extruder_id": ["1", "1"], "printer_extruder_variant": [STANDARD, HIGH_FLOW],
        "machine_max_speed_x": ["100", "200", "300", "400"], "nozzle_diameter": ["0.4"]
    });
    let mut settings = input::settings("Missing Process", "0.2");
    settings["inherits_group"] = json!(["", "", "Parent Printer"]);
    settings["printer_extruder_id"] = json!(["1", "1"]);
    settings["printer_extruder_variant"] = json!(variants);
    settings["machine_max_speed_x"] = json!(limits);
    settings["different_settings_to_system"] = json!([
        "",
        "",
        "machine_max_speed_x;printer_extruder_id;printer_extruder_variant"
    ]);
    let Some(case) = Case::with_catalog(label, settings, input::catalog(&[], &[parent])) else {
        return;
    };
    let native = &case.native["projects"][0]["result"]["printer"];
    assert_eq!(native["dirty"], true, "{label} native dirty");
    let serialized = native["edited"]["config"]["machine_max_speed_x"]["serialized"]
        .as_str()
        .unwrap();
    let expected: Vec<String> = serialized.split(',').map(str::to_owned).collect();
    case.write(
        "native-premise.json",
        &json!({"passed": true, "serialized": serialized, "values": expected}),
    );
    let view = case
        .api()
        .await
        .unwrap_or_else(|error| panic!("{label}: {error}"));
    assert_eq!(
        view["preset_selection"]["printer"]["edited"]["config"]["machine_max_speed_x"],
        json!(expected),
        "{label} native {serialized}"
    );
}
