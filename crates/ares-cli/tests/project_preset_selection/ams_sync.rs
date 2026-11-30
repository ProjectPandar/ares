use std::fs;

use ares_core::{PresetCatalogHandle, SliceError};
use serde_json::{Value, json};

use super::{native_environment, support};

#[path = "ams_sync/fixtures.rs"]
mod fixtures;
#[path = "ams_sync/matching.rs"]
mod matching;
#[path = "ams_sync/modes.rs"]
mod modes;
#[path = "ams_sync/shapes.rs"]
mod shapes;

// Keep the regression commit runnable until the catalog gains the inherent method.
trait MissingAmsOperation {
    fn sync_ams_list(&self, request: &Value) -> Result<Value, SliceError>;
}

impl MissingAmsOperation for PresetCatalogHandle {
    fn sync_ams_list(&self, _: &Value) -> Result<Value, SliceError> {
        Err(SliceError::InvalidInput(
            "catalog AMS sync is not implemented".into(),
        ))
    }
}

fn invoke(catalog: &Value, fixture: &Value) -> Result<Value, String> {
    let handle =
        PresetCatalogHandle::from_json(&catalog.to_string()).expect("synthetic catalog must load");
    let request = serde_json::from_value(fixture.clone()).map_err(|error| error.to_string())?;
    handle
        .sync_ams_list(&request)
        .map(|result| serde_json::to_value(result).unwrap())
        .map_err(|error| error.to_string())
}

#[derive(Default)]
struct Checks(Vec<String>);

impl Checks {
    fn compare(&mut self, label: &str, catalog: &Value, fixture: &Value) {
        if let Err(error) = compare(label, catalog, fixture) {
            self.0.push(format!("{label}: {error}"));
        }
    }

    fn rejects(&mut self, label: &str, catalog: &Value, fixture: &Value, expected: &str) {
        if let Err(error) = rejects(label, catalog, fixture, expected) {
            self.0.push(format!("{label}: {error}"));
        }
    }

    fn finish(self) {
        assert!(self.0.is_empty(), "{}", self.0.join("\n"));
    }
}

fn compare(label: &str, catalog: &Value, fixture: &Value) -> Result<(), String> {
    let Some(binary) = native_environment::binary("ARES_ORCA_PRESET_SELECT_BIN") else {
        return Ok(());
    };
    let Some(root) = support::native_fixture(label, catalog) else {
        return Ok(());
    };
    write_json(&root.join("catalog.json"), catalog);
    let observed = support::run_native(
        &binary,
        &root,
        &json!({
            "data_directory": root.join("data"),
            "output": root.join("native.json"),
            "ams_sync": fixture,
        }),
    );
    let native = observed
        .get("ams_sync")
        .expect("observer must support the AMS action");
    let result = invoke(catalog, fixture);
    write_json(&root.join("ares.json"), &json!(result));
    let result = result?;
    let notices: Vec<_> = native["notices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|notice| json!({"tray_key": notice["tray_key"], "code": notice["code"]}))
        .collect();
    let expected = json!({
        "state": native["state"], "mapping": native["mapping"], "notices": notices,
        "sync_count": native["sync_count"], "same_tray_slot_groups": native["same_tray_slot_groups"],
        "extruder_tray_keys": native["extruder_tray_keys"],
        "system_filaments_to_install": install_requests(native, fixture),
    });
    assert_eq!(result, expected, "{label}");
    assert_install_effect(&result, native);
    Ok(())
}

#[test]
fn browser_binding_requests_match_the_native_slot_state() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../web/e2e/ams-sync-page/fixture.json"
    ))
    .unwrap();
    let mut checks = Checks::default();
    for mode in fixture["modes"].as_array().unwrap() {
        let mut request = fixture["request"].clone();
        request["mode"] = mode.clone();
        checks.compare(
            mode["kind"].as_str().unwrap(),
            &fixture["catalog"],
            &request,
        );
    }
    checks.finish();
}

fn install_requests(native: &Value, fixture: &Value) -> Vec<String> {
    if native["sync_count"] == 0 || fixture["mode"]["kind"] == "colour_only" {
        return Vec::new();
    }
    let system = native["before_install"]["system_visibility"]
        .as_object()
        .unwrap();
    let mut names: Vec<_> = native["state"]["filaments"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| system.contains_key(*name))
        .map(str::to_owned)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn assert_install_effect(result: &Value, native: &Value) {
    let mut installed: std::collections::BTreeSet<_> =
        native["before_install"]["installed_filaments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap())
            .collect();
    let mut visibility = native["before_install"]["system_visibility"].clone();
    for name in result["system_filaments_to_install"].as_array().unwrap() {
        let name = name.as_str().unwrap();
        installed.insert(name);
        visibility[name] = json!(true);
    }
    assert_eq!(
        json!(installed),
        native["after_install"]["installed_filaments"]
    );
    assert_eq!(visibility, native["after_install"]["system_visibility"]);
}

fn rejects(label: &str, catalog: &Value, fixture: &Value, expected: &str) -> Result<(), String> {
    let result = invoke(catalog, fixture);
    if let Some(root) = support::native_fixture(label, catalog) {
        write_json(&root.join("catalog.json"), catalog);
        write_json(&root.join("request.json"), fixture);
        write_json(&root.join("ares.json"), &json!(result));
    }
    match result {
        Ok(_) => Err("invalid AMS request unexpectedly succeeded".to_owned()),
        Err(error) if error.contains(expected) => Ok(()),
        Err(error) => Err(error),
    }
}

fn write_json(path: &std::path::Path, value: &Value) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}
