use std::path::Path;

use serde_json::{Value, json};

use super::vendor_preset_fixture::{FILAMENT, compare_filament_admission, read_json, write_json};

const PARENT: &str = "filament/fdm_filament_pla.json";
const LIBRARY_PARENT: &str = "OrcaFilamentLibrary/filament/base/fdm_filament_pla.json";

#[test]
fn authored_id_matches_native() {
    compare("authored-id", true, |_, _, _| {});
}

#[test]
fn omitted_id_matches_native_rejection() {
    compare("omitted-id", false, |_, _, leaf| remove_id(leaf));
}

#[test]
fn empty_id_matches_native_rejection() {
    compare("empty-id", false, |_, _, leaf| {
        leaf["filament_id"] = "".into()
    });
}

#[test]
fn inherited_id_matches_native() {
    compare("inherited-id", true, |_, vendor, leaf| {
        remove_id(leaf);
        write_id(&vendor.join(PARENT));
    });
}

#[test]
fn base_library_id_matches_native() {
    compare("base-library-id", true, |system, _, leaf| {
        remove_id(leaf);
        write_id(&system.join(LIBRARY_PARENT));
    });
}

#[test]
fn include_only_id_matches_native_rejection() {
    compare("include-only-id", false, |system, vendor, leaf| {
        remove_id(leaf);
        leaf["include"] = json!(["ares_admission_include"]);
        stage_sibling(
            system,
            vendor,
            "ares_admission_include",
            json!({
                "type": "filament", "from": "system", "version": "2.5.0",
                "instantiation": "false", "filament_id": "aresIncludeId"
            }),
        );
    });
}

#[test]
fn unselected_missing_id_matches_native_rejection() {
    compare("unselected-bad-id", false, |system, vendor, leaf| {
        let mut sibling = leaf.clone();
        remove_id(&mut sibling);
        stage_sibling(system, vendor, "ares_unselected_without_id", sibling);
    });
}

#[test]
fn template_stem_exemption_matches_native() {
    compare_filament_admission("vendor-id-template-vendor", true, |datadir| {
        let system = datadir.join("system");
        let mut leaf = read_json(&system.join("Creality").join(FILAMENT));
        remove_id(&mut leaf);
        leaf["name"] = "Ares Template Fixture".into();
        write_json(
            &system.join("Template.json"),
            &json!({
                "name": "Ares Custom Display Name", "version": "2.5.0",
                "filament_list": [row("Ares Template Fixture", "filament/ares-template.json")],
            }),
        );
        let path = system.join("Template/filament/ares-template.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        write_json(&path, &leaf);
        path
    });
}

fn compare(label: &str, admitted: bool, edit: impl FnOnce(&Path, &Path, &mut Value)) {
    compare_filament_admission(&format!("vendor-id-{label}"), admitted, |datadir| {
        let system = datadir.join("system");
        let vendor = system.join("Creality");
        let path = vendor.join(FILAMENT);
        let mut leaf = read_json(&path);
        assert_eq!(leaf["filament_id"], "OFDSrzZ8");
        assert_eq!(leaf["inherits"], "fdm_filament_pla");
        assert_eq!(leaf["instantiation"], "true");
        edit(&system, &vendor, &mut leaf);
        write_json(&path, &leaf);
        path
    });
}

fn remove_id(leaf: &mut Value) {
    assert!(
        leaf.as_object_mut()
            .unwrap()
            .remove("filament_id")
            .is_some()
    );
}

fn write_id(path: &Path) {
    let mut parent = read_json(path);
    assert_eq!(parent["name"], "fdm_filament_pla");
    assert_eq!(parent["instantiation"], "false");
    assert!(parent.get("filament_id").is_none());
    parent["filament_id"] = "aresAncestorId".into();
    write_json(path, &parent);
}

fn row(name: &str, sub_path: &str) -> Value {
    json!({ "name": name, "sub_path": sub_path })
}

fn stage_sibling(system: &Path, vendor: &Path, name: &str, mut preset: Value) {
    let sub_path = format!("filament/{name}.json");
    preset["name"] = name.into();
    write_json(&vendor.join(&sub_path), &preset);
    let path = system.join("Creality.json");
    let mut index = read_json(&path);
    let rows = index["filament_list"].as_array_mut().unwrap();
    let position = rows
        .iter()
        .position(|entry| entry["sub_path"] == FILAMENT)
        .unwrap();
    rows.insert(position, row(name, &sub_path));
    write_json(&path, &index);
}
