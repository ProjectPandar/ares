use serde_json::{Value, json};

use super::vendor_preset_fixture::{
    FILAMENT, MACHINE, compare_vendor_admission, read_json, write_json,
};

const SIBLING: &str = "machine/admission-sibling.json";
const NAME: &str = "Unselected Printer";

#[test]
fn registered_model_and_variant_match_native() {
    compare("registered", true, |_| {});
}

#[test]
fn inherited_model_and_variant_match_native() {
    compare("inherited", true, |sibling| {
        sibling["inherits"] = "Creality Ender-3 0.4 nozzle".into();
        let fields = sibling.as_object_mut().unwrap();
        fields.remove("printer_model").unwrap();
        fields.remove("printer_variant").unwrap();
    });
}

#[test]
fn missing_model_matches_native_rejection() {
    compare("missing-model", false, |sibling| {
        sibling
            .as_object_mut()
            .unwrap()
            .remove("printer_model")
            .unwrap();
    });
}

#[test]
fn empty_variant_matches_native_rejection() {
    compare("empty-variant", false, |sibling| {
        sibling["printer_variant"] = "".into();
    });
}

#[test]
fn unregistered_model_matches_native_rejection() {
    compare("unregistered-model", false, |sibling| {
        sibling["printer_model"] = "Unregistered Model".into();
    });
}

#[test]
fn unregistered_variant_matches_native_rejection() {
    compare("unregistered-variant", false, |sibling| {
        sibling["printer_variant"] = "0.4-Unregistered".into();
    });
}

#[test]
fn config_only_machine_bypasses_printer_admission() {
    compare("config-only", true, |sibling| {
        sibling["instantiation"] = "false".into();
        sibling["printer_model"] = "Unregistered Model".into();
    });
}

fn compare(case: &str, admitted: bool, edit: impl FnOnce(&mut Value)) {
    compare_vendor_admission(&format!("vendor-printer-{case}"), admitted, |datadir| {
        let system = datadir.join("system");
        let vendor = system.join("Creality");
        let mut sibling = read_json(&vendor.join(MACHINE));
        assert_eq!(sibling["printer_model"], "Creality Ender-3");
        assert_eq!(sibling["printer_variant"], "0.4");
        assert_eq!(sibling["instantiation"], "true");
        sibling["name"] = NAME.into();
        edit(&mut sibling);
        write_json(&vendor.join(SIBLING), &sibling);

        let path = system.join("Creality.json");
        let mut manifest = read_json(&path);
        let rows = manifest["machine_list"].as_array_mut().unwrap();
        let selected = rows
            .iter()
            .position(|row| row["sub_path"] == MACHINE)
            .unwrap();
        rows.insert(selected + 1, json!({"name": NAME, "sub_path": SIBLING}));
        write_json(&path, &manifest);
        vendor.join(FILAMENT)
    });
}
