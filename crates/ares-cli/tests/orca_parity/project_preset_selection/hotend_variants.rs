use ares_core::decode_config_value_by_key;
use serde_json::{Value, json};
use std::collections::BTreeSet;

use super::{
    input,
    support::{Case, wire},
};

const CURRENT: &str = "Current Printer";
const FORMER: &str = "Former Printer";
const STANDARD: &str = "Direct Drive Standard";
const HIGH_FLOW: &str = "Direct Drive High Flow";
const COOLING: &str = "hotend_cooling_rate";
const HEATING: &str = "hotend_heating_rate";

#[tokio::test]
async fn protected_hotend_rates_follow_the_exact_parent_layout_on_open() {
    check(settings(CURRENT, true, true), true, ["5,7", "8,9"], false).await;
}

#[tokio::test]
async fn protected_hotend_rates_follow_the_renamed_parent_layout() {
    check(settings(FORMER, true, true), true, ["5,7", "8,9"], true).await;
}

#[tokio::test]
async fn protected_hotend_rates_already_in_parent_order_are_unchanged() {
    check(settings(FORMER, false, true), true, ["5,7", "8,9"], true).await;
}

#[tokio::test]
async fn unprotected_hotend_rates_take_the_parent_values() {
    check(settings(FORMER, true, false), true, ["2,3", "4,6"], true).await;
}

#[tokio::test]
async fn omitted_hotend_rates_in_a_loaded_printer_take_the_variant_width() {
    let mut settings = settings(FORMER, false, false);
    let fields = settings.as_object_mut().unwrap();
    fields.remove(COOLING);
    fields.remove(HEATING);
    check(settings, false, ["2,2", "2,2"], true).await;
}

fn settings(parent: &str, swapped: bool, protected: bool) -> Value {
    let mut settings = input::settings("Project Process", "0.2");
    settings["printer_settings_id"] = json!("Project Printer");
    settings["printer_model"] = json!("Acme M");
    settings["printer_variant"] = json!("0.4");
    settings["nozzle_diameter"] = json!(["0.4", "0.4"]);
    settings["filament_settings_id"] = json!(["First Material", "Second Material"]);
    settings["filament_colour"] = json!(["#AABBCC", "#332211"]);
    settings["filament_diameter"] = json!(["1.75", "1.75"]);
    settings["filament_ids"] = json!(["p1", "p2"]);
    settings["inherits_group"] = json!(["", "", "", parent]);
    settings["different_settings_to_system"] = json!([
        "",
        "",
        "",
        if protected {
            "hotend_cooling_rate;hotend_heating_rate"
        } else {
            ""
        }
    ]);
    settings["printer_extruder_id"] = if swapped {
        json!(["2", "1"])
    } else {
        json!(["1", "2"])
    };
    settings["printer_extruder_variant"] = if swapped {
        json!([HIGH_FLOW, STANDARD])
    } else {
        json!([STANDARD, HIGH_FLOW])
    };
    settings[COOLING] = if swapped {
        json!(["7", "5"])
    } else {
        json!(["5", "7"])
    };
    settings[HEATING] = if swapped {
        json!(["9", "8"])
    } else {
        json!(["8", "9"])
    };
    settings
}

fn catalog(authored_rates: bool) -> Value {
    let mut printer = json!({
        "type": "machine", "name": CURRENT, "renamed_from": FORMER, "from": "system",
        "instantiation": "true", "version": "02.05.00.00",
        "printer_technology": "FFF", "printer_model": "Acme M", "printer_variant": "0.4",
        "nozzle_diameter": ["0.4", "0.4"], "printer_extruder_id": ["1", "2"],
        "printer_extruder_variant": [STANDARD, HIGH_FLOW]
    });
    if authored_rates {
        printer[COOLING] = json!(["2", "3"]);
        printer[HEATING] = json!(["4", "6"]);
    }
    let mut catalog = input::catalog(&[printer], &[]);
    catalog["vendors"][0]["index"]["machine_model_list"] =
        json!([{"name": "Acme M", "sub_path": "machine/model.json"}]);
    catalog["vendors"][0]["files"]["machine/model.json"] = json!({
        "type": "machine_model", "name": "Acme M", "model_id": "Acme M", "nozzle_diameter": "0.4",
        "machine_tech": "FFF", "family": "Acme", "url": "", "bed_model": "", "bed_texture": "",
        "default_materials": ""
    });
    catalog
}

async fn check(settings: Value, authored_rates: bool, expected: [&str; 2], check_slice: bool) {
    let Some(case) =
        Case::with_catalog("selection-hotend-rates", settings, catalog(authored_rates))
    else {
        return;
    };
    let native = &case.native["projects"][0]["result"]["printer"];
    assert_eq!(native["selected"]["name"], CURRENT);
    assert_eq!(native["selected"]["system"], true);
    assert_eq!(
        native["edited"]["config"]["printer_extruder_id"]["serialized"],
        "1,2"
    );
    for (key, expected) in [COOLING, HEATING].into_iter().zip(expected) {
        assert_eq!(native["edited"]["config"][key]["serialized"], expected);
    }
    case.write(
        "native-premise.json",
        &json!({"selected": CURRENT, "rates": expected}),
    );

    let opened = case.open_project().await.unwrap();
    let slice = if check_slice {
        Some(case.api().await.unwrap())
    } else {
        None
    };
    compare_printer(native, &opened["printer"], "GUI open");
    if let Some(slice) = slice {
        compare_printer(
            native,
            &slice["preset_selection"]["printer"],
            "slice-facing Always",
        );
    }
}

fn compare_printer(native: &Value, ares: &Value, route: &str) {
    for role in ["selected", "edited"] {
        assert_eq!(
            native[role]["name"], ares[role]["name"],
            "{route} {role} name"
        );
        assert_eq!(
            native[role]["system"], ares[role]["system"],
            "{route} {role} system status"
        );
        let native = native[role]["config"].as_object().unwrap();
        let ares = ares[role]["config"].as_object().unwrap();
        let differences = native
            .keys()
            .chain(ares.keys())
            .filter(|&key| {
                let (Some(native), Some(ares)) = (native.get(key), ares.get(key)) else {
                    return true;
                };
                let native = native["serialized"].as_str().unwrap();
                let ares = wire(key, ares);
                let decode = |value| {
                    let decoded = decode_config_value_by_key(key, value)
                        .unwrap_or_else(|err| panic!("{key}: {err}"));
                    serde_json::from_str::<Value>(&decoded).unwrap()
                };
                native != ares && decode(native) != decode(&ares)
            })
            .collect::<BTreeSet<_>>();
        assert!(
            differences.is_empty(),
            "{route} {role} complete printer config differs at {differences:?}"
        );
    }
}
