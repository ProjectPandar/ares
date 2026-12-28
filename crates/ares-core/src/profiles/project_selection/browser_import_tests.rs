//! Incremental imports must equal a full load of the same catalog: every
//! collection, not only the newly imported preset.

use super::{
    LoadedCatalog, collection::Collection, load_preset_bundle, load_preset_bundle_from_handle,
    loaded_catalog,
};
use crate::ProfileKind;
use crate::profiles::catalog::PresetCatalogHandle;
use serde_json::{Value, json};

fn vendor(name: &str, lists: Value, files: Value) -> String {
    let mut index = json!({"name": name});
    for key in [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ] {
        if let Some(entries) = lists.get(key) {
            index[key] = entries.clone();
        }
    }
    json!({"id": name, "index": index, "files": files}).to_string()
}

fn library() -> String {
    vendor(
        "OrcaFilamentLibrary",
        json!({"filament_list": [{"sub_path": "lib_base.json"}]}),
        json!({"lib_base.json": {
            "type": "filament", "name": "fdm_filament_common", "instantiation": "false"
        }}),
    )
}

fn acme() -> String {
    vendor(
        "Acme",
        json!({
            "machine_model_list": [{"name": "ACME", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "machine_base.json"}, {"sub_path": "machine_m1.json"}],
            "process_list": [{"sub_path": "process_base.json"}, {"sub_path": "process_std.json"}],
            "filament_list": [{"sub_path": "filament_pla.json"}]
        }),
        json!({
            "model.json": {"name": "ACME", "nozzle_diameter": "0.4"},
            "machine_base.json": {
                "type": "machine", "name": "fdm_acme_common", "instantiation": "false",
                "printer_model": "ACME", "printer_notes": "ACME"
            },
            "machine_m1.json": {
                "type": "machine", "name": "AcmeM1", "inherits": "fdm_acme_common",
                "from": "system", "instantiation": "true", "printer_model": "ACME",
                "printer_variant": "0.4", "nozzle_diameter": [0.4],
                "renamed_from": "Old Printer"
            },
            "process_base.json": {
                "type": "process", "name": "fdm_process_common", "instantiation": "false"
            },
            "process_std.json": {
                "type": "process", "name": "0.20mm Standard @AcmeM1",
                "inherits": "fdm_process_common", "from": "system",
                "instantiation": "true", "layer_height": "0.2",
                "renamed_from": "Old Process"
            },
            "filament_pla.json": {
                "type": "filament", "name": "Acme PLA", "inherits": "fdm_filament_common",
                "from": "system", "instantiation": "true", "filament_diameter": [1.75],
                "renamed_from": "Old Filament"
            }
        }),
    )
}

const LOOKUPS: &[&str] = &[
    "Default Setting",
    "Default Printer",
    "Default Filament",
    "Old Process",
    "Old Printer",
    "Old Filament",
    "0.20mm Standard @AcmeM1",
    "AcmeM1",
    "Acme PLA",
    "0.20mm my process",
    "A1 mine",
    "Bambu PLA mine",
    "Zeta process",
    "Zeta printer",
    "Zeta filament",
    "Parent Process",
    "Child Process",
    "Bundle Process",
    "Bundle Printer",
    "Bundle Filament",
];

#[derive(Debug, PartialEq)]
struct Snapshot {
    process: Value,
    filament: Value,
    machine: Value,
    lookups: Vec<Option<String>>,
}

fn collection(collection: &Collection) -> Value {
    json!({
        "records": serde_json::to_value(&collection.records).unwrap(),
    })
}

fn snapshot(loaded: &LoadedCatalog) -> Snapshot {
    let process = loaded.collection(ProfileKind::Process).unwrap();
    let filament = loaded.collection(ProfileKind::Filament).unwrap();
    let machine = loaded.collection(ProfileKind::Machine).unwrap();
    let lookups = LOOKUPS
        .iter()
        .map(|name| {
            [process, filament, machine]
                .into_iter()
                .find_map(|collection| {
                    collection
                        .find(name)
                        .map(|index| collection.records[index].name.clone())
                })
        })
        .collect();
    Snapshot {
        process: collection(process),
        filament: collection(filament),
        machine: collection(machine),
        lookups,
    }
}

struct Scenario {
    vendors: String,
    imports: Vec<String>,
    transport: String,
    handle: PresetCatalogHandle,
}

impl Scenario {
    fn new() -> Self {
        let lib = library();
        let acme = acme();
        let mut handle = PresetCatalogHandle::new();
        handle.add_vendor(lib.as_bytes()).unwrap();
        handle.add_vendor(acme.as_bytes()).unwrap();
        let vendors = format!("[{lib},{acme}]");
        let transport = format!(r#"{{"vendors":{vendors},"imports":[]}}"#);
        load_preset_bundle_from_handle(&handle, &transport).unwrap();
        Self {
            transport,
            vendors,
            imports: Vec::new(),
            handle,
        }
    }

    fn import(&mut self, input: &[u8], filename: &str) {
        let bundle = crate::profiles::import::parse_preset_bundle(input, filename).unwrap();
        self.imports.push(serde_json::to_string(&bundle).unwrap());
        self.transport = format!(
            r#"{{"vendors":{},"imports":[{}]}}"#,
            self.vendors,
            self.imports.join(",")
        );
        self.handle.add_import(input, filename).unwrap();
        load_preset_bundle_from_handle(&self.handle, &self.transport).unwrap();
    }

    fn assert_matches_full_load(&self, label: &str) {
        let incremental = loaded_catalog(&self.transport).unwrap();
        let incremental = snapshot(&incremental);
        let fresh_transport = format!("{}\n", self.transport);
        load_preset_bundle(&fresh_transport).unwrap();
        let fresh = loaded_catalog(&fresh_transport).unwrap();
        let fresh = snapshot(&fresh);
        assert_eq!(
            incremental, fresh,
            "incremental differs from full load at {label}"
        );
        // Restore the handle-backed loaded catalog so the next import takes the incremental path.
        load_preset_bundle_from_handle(&self.handle, &self.transport).unwrap();
    }
}

fn process(name: &str, inherits: Option<&str>) -> String {
    let mut object = json!({
        "type": "process", "name": name, "version": "2.5.0",
        "from": "User", "instantiation": "true",
        "print_settings_id": name, "layer_height": "0.25",
        "compatible_printers": ["AcmeM1"]
    });
    if let Some(parent) = inherits {
        object["inherits"] = json!(parent);
    }
    object.to_string()
}

fn machine(name: &str) -> String {
    json!({
        "type": "machine", "name": name, "version": "2.5.0",
        "from": "User", "instantiation": "true",
        "printer_settings_id": name, "nozzle_diameter": [0.4],
        "printer_model": "ACME", "printer_variant": "0.4"
    })
    .to_string()
}

fn filament(name: &str) -> String {
    json!({
        "type": "filament", "name": name, "version": "2.5.0",
        "from": "User", "instantiation": "true",
        "filament_settings_id": name, "filament_diameter": [1.75],
        "filament_type": ["PLA"]
    })
    .to_string()
}

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        for (name, bytes) in entries {
            writer
                .start_file::<_, ()>(*name, zip::write::FileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut writer, bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

#[test]
fn incremental_imports_match_full_collections() {
    let mut around = Scenario::new();
    around.assert_matches_full_load("initial");
    for (name, input) in [
        ("0.20mm my process", process("0.20mm my process", None)),
        ("Zeta process", process("Zeta process", None)),
        ("A1 mine", machine("A1 mine")),
        ("Zeta printer", machine("Zeta printer")),
        ("Bambu PLA mine", filament("Bambu PLA mine")),
        ("Zeta filament", filament("Zeta filament")),
    ] {
        around.import(input.as_bytes(), &format!("{name}.json"));
        around.assert_matches_full_load(name);
    }

    let mut sequential = Scenario::new();
    for (name, input) in [
        ("A1 mine", machine("A1 mine")),
        ("0.20mm my process", process("0.20mm my process", None)),
        ("Bambu PLA mine", filament("Bambu PLA mine")),
    ] {
        sequential.import(input.as_bytes(), &format!("{name}.json"));
        sequential.assert_matches_full_load(name);
    }

    let mut child = Scenario::new();
    let child_process = process("Child Process", Some("Parent Process"));
    child.import(child_process.as_bytes(), "child.json");
    child.assert_matches_full_load("child before parent");
    let parent_process = process("Parent Process", None);
    child.import(parent_process.as_bytes(), "parent.json");
    child.assert_matches_full_load("parent after child");

    let mut bundle = Scenario::new();
    let bundle_printer = machine("Bundle Printer");
    let bundle_filament = filament("Bundle Filament");
    let bundle_process = process("Bundle Process", None);
    let archive = zip_bytes(&[
        (
            "bundle_structure.json",
            br#"{"id":"bundle-1","name":"Bundle","version":"1.0.0"}"#,
        ),
        ("printer.json", bundle_printer.as_bytes()),
        ("filament.json", bundle_filament.as_bytes()),
        ("process.json", bundle_process.as_bytes()),
    ]);
    bundle.import(&archive, "bundle.orca_printer");
    bundle.assert_matches_full_load("orca_printer bundle");
}
