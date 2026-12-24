use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{input, support::Case};

const PRINTER: &str = "Bambu Lab H2D 0.6 nozzle";
const CURRENT: &str = "Bambu PLA Basic @BBL H2D 0.6 nozzle";
const LEGACY: &str = "Bambu PLA Basic @BBL H2D";
const RENAMED: &str = "Former System Material";

#[tokio::test]
async fn single_filament_legacy_name_selects_the_current_system_config() {
    check(settings(LEGACY), settings(CURRENT)).await;
}

#[tokio::test]
async fn single_filament_legacy_parent_selects_the_current_system_config() {
    check(child(LEGACY), child(CURRENT)).await;
}

#[tokio::test]
async fn single_filament_catalog_rename_still_resolves_the_parent() {
    check(child(RENAMED), child(CURRENT)).await;
}

#[tokio::test]
async fn multiple_filaments_still_resolve_the_first_legacy_name() {
    check(multiple(LEGACY), multiple(CURRENT)).await;
}

fn settings(filament: &str) -> Value {
    let mut settings = input::settings("Project Process", "0.2");
    settings["printer_settings_id"] = json!(PRINTER);
    settings["filament_settings_id"] = json!([filament]);
    settings["filament_type"] = json!(["PLA"]);
    settings["nozzle_temperature"] = json!(["219"]);
    settings["different_settings_to_system"] = json!(["", "", ""]);
    settings
}

fn child(parent: &str) -> Value {
    let mut settings = settings("Project Material");
    settings["inherits_group"] = json!(["", parent, ""]);
    settings
}

fn multiple(first: &str) -> Value {
    let mut settings = settings(first);
    settings["filament_settings_id"] = json!([first, "Second Material"]);
    settings["filament_colour"] = json!(["#AABBCC", "#332211"]);
    settings["filament_ids"] = json!(["fixture-filament", "fixture-second"]);
    settings["filament_type"] = json!(["PLA", "PLA"]);
    settings["filament_diameter"] = json!(["1.75", "1.75"]);
    settings["nozzle_temperature"] = json!(["219", "218"]);
    settings["different_settings_to_system"] = json!(["", "", "", ""]);
    settings
}

async fn check(settings: Value, modern: Value) {
    let catalog = input::catalog(
        &[json!({
            "type": "filament", "name": CURRENT, "from": "system", "instantiation": "true",
            "version": "02.05.00.00", "filament_id": "system-pla", "renamed_from": RENAMED,
            "filament_type": ["PLA"], "filament_diameter": ["1.75"], "nozzle_temperature": ["231"]
        })],
        &[],
    );
    let Some(case) = Case::with_native_controls(
        "selection-filament-conversion",
        settings,
        catalog,
        std::slice::from_ref(&modern),
    ) else {
        return;
    };
    let native = &case.native["projects"][0]["result"]["filament"];
    let native_modern = &case.native["projects"][1]["result"]["filament"];
    assert_eq!(native["selected"]["name"], CURRENT);
    assert_eq!(native["selected"]["system"], true);
    assert_same_config(native, native_modern, "Native");
    case.write("native-premise.json", &json!({"selected": CURRENT}));

    let modern = case.boundary(&modern, true).await.unwrap();
    let view = case.api().await.unwrap();
    let ares = &view["preset_selection"]["filament"];
    let ares_modern = &modern["preset_selection"]["filament"];
    assert_same_config(ares, ares_modern, "Ares");
    assert_eq!(ares["selected"]["name"], native["selected"]["name"]);
    assert_eq!(ares["selected"]["system"], native["selected"]["system"]);
}

fn assert_same_config(actual: &Value, modern: &Value, engine: &str) {
    for preset in ["selected", "edited"] {
        let actual = actual[preset]["config"].as_object().unwrap();
        let modern = modern[preset]["config"].as_object().unwrap();
        let differences = actual
            .keys()
            .chain(modern.keys())
            .filter(|&key| actual.get(key) != modern.get(key))
            .collect::<BTreeSet<_>>();
        assert!(
            differences.is_empty(),
            "{engine} {preset} filament config differs from current spelling: {differences:?}"
        );
    }
}
