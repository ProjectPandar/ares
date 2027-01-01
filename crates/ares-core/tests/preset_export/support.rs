use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use ares_core::{PresetCatalogHandle, PresetExportKind, PresetExportRequest};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) const TIME: &str = "20261230123456";

pub(super) fn vendor() -> Value {
    let printers = [
        ("Printer One", "Model One", "0.4", "p1"),
        ("Printer Two", "Model Two", "0.4", "p2"),
        ("Printer Three", "Model Three", "0.4", "p3"),
    ];
    let mut machine_list = Vec::new();
    let mut machine_model_list = Vec::new();
    let mut files = serde_json::Map::new();
    for (name, model, variant, stem) in printers {
        machine_list.push(json!({"name": name, "sub_path": format!("machine/{stem}.json")}));
        machine_model_list.push(json!({"name": model, "sub_path": format!("model/{stem}.json")}));
        files.insert(
            format!("model/{stem}.json"),
            json!({
                "name": model, "model_id": model, "nozzle_diameter": "0.4",
                "machine_tech": "FFF", "family": "Fixture", "url": "",
                "bed_model": "", "bed_texture": "", "default_materials": ""
            }),
        );
        files.insert(
            format!("machine/{stem}.json"),
            json!({
                "type": "machine", "name": name, "from": "system", "instantiation": "true",
                "version": "2.5.0.0", "printer_technology": "FFF",
                "printer_model": model, "printer_variant": variant,
                "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"],
                "printable_height": "250",
                "default_print_profile": format!("System Process {stem}"),
                "default_filament_profile": ["Base Filament @Acme"],
                "bed_custom_texture": "", "bed_custom_model": ""
            }),
        );
    }
    let mut process_list = Vec::new();
    for (name, stem) in [
        ("Printer One", "p1"),
        ("Printer Two", "p2"),
        ("Printer Three", "p3"),
    ] {
        process_list.push(json!({"name": format!("System Process {stem}"), "sub_path": format!("process/{stem}.json")}));
        files.insert(
            format!("process/{stem}.json"),
            json!({
                "type": "process", "name": format!("System Process {stem}"),
                "from": "system", "instantiation": "true", "version": "2.5.0.0",
                "layer_height": "0.2", "compatible_printers": [name]
            }),
        );
    }
    let mut filament_list = Vec::new();
    for (name, vendor, compatible, stem) in [
        ("Base Filament @Acme", "Acme", "Printer One", "f1"),
        ("Base Filament @Beta", "Beta", "Printer Two", "f2"),
        ("Base Filament @Gamma", "Gamma", "Printer Three", "f3"),
    ] {
        filament_list.push(json!({"name": name, "sub_path": format!("filament/{stem}.json")}));
        files.insert(
            format!("filament/{stem}.json"),
            json!({
                "type": "filament", "name": name, "from": "system", "instantiation": "true",
                "version": "2.5.0.0", "filament_id": format!("F-{stem}"),
                "filament_type": ["PLA"], "filament_diameter": ["1.75"],
                "compatible_printers": [compatible],
                "filament_max_volumetric_speed": ["10"]
            }),
        );
        let _ = vendor;
    }
    json!({
        "id": "FixtureVendor",
        "index": {
            "name": "FixtureVendor", "version": "02.05.00.00",
            "machine_model_list": machine_model_list,
            "machine_list": machine_list,
            "process_list": process_list,
            "filament_list": filament_list
        },
        "files": files
    })
}

pub(super) fn user_bytes(document: Value) -> Vec<u8> {
    serde_json::to_vec(&document).unwrap()
}

pub(super) fn handle() -> PresetCatalogHandle {
    let mut handle = PresetCatalogHandle::new();
    handle
        .add_vendor(&serde_json::to_vec(&vendor()).unwrap())
        .unwrap();
    let users = [
        json!({
            "type": "machine", "from": "User", "name": "My Printer", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "Printer One",
            "printer_settings_id": "My Printer",
            "print_host": "http://printer.invalid", "print_host_webui": "http://web.invalid",
            "printhost_apikey": "secret", "printhost_cafile": "/tmp/ca.pem",
            "printhost_user": "bob", "printhost_password": "pw", "printhost_port": "8883",
            "bed_custom_texture": "/beds/texture.PNG", "bed_custom_model": "/beds/model.stl",
            "hotend_cooling_rate": ["3"]
        }),
        json!({
            "type": "machine", "from": "User", "name": "No Bed Printer", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "Printer Two",
            "printer_settings_id": "No Bed Printer"
        }),
        json!({
            "type": "process", "from": "User", "name": "My Process", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "System Process p1",
            "print_settings_id": "My Process", "layer_height": "0.25"
        }),
        json!({
            "type": "process", "from": "User", "name": "My Other Process", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "System Process p2",
            "print_settings_id": "My Other Process", "layer_height": "0.28"
        }),
        json!({
            "type": "process", "from": "User", "name": "Third Process", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "System Process p3",
            "print_settings_id": "Third Process", "layer_height": "0.3"
        }),
        json!({
            "type": "filament", "from": "User", "name": "My PLA @Acme", "version": "2.5.0.0",
            "instantiation": "true", "filament_settings_id": "My PLA @Acme",
            "compatible_printers": ["Printer One"], "filament_type": ["PLA"],
            "filament_diameter": ["1.75"], "filament_max_volumetric_speed": ["12"]
        }),
        json!({
            "type": "filament", "from": "User", "name": "My PLA Variant @Acme", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "My PLA @Acme",
            "filament_settings_id": "My PLA Variant @Acme", "filament_max_volumetric_speed": ["15"]
        }),
        json!({
            "type": "filament", "from": "User", "name": "Other @Beta", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "Base Filament @Beta",
            "filament_settings_id": "Other @Beta", "filament_max_volumetric_speed": ["9"]
        }),
    ];
    for user in users {
        handle.add_import(&user_bytes(user), "user.json").unwrap();
    }
    handle
}

pub(super) fn make_request(kind: PresetExportKind, selected: &[&str]) -> PresetExportRequest {
    PresetExportRequest {
        kind,
        selected: selected.iter().map(|name| (*name).to_owned()).collect(),
        bed_files: BTreeMap::new(),
        local_time: TIME.to_owned(),
    }
}

pub(super) fn archive(
    bytes: &[u8],
) -> Vec<(String, CompressionMethod, Option<zip::DateTime>, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let method = entry.compression();
        let time = entry.last_modified();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        out.push((name, method, time, bytes));
    }
    out
}

pub(super) fn build_archive(
    manifest: &Value,
    printer: &Value,
    process: &Value,
    assets: &[(&str, &[u8])],
) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default();
        let mut add = |name: &str, bytes: &[u8]| {
            writer.start_file::<_, ()>(name, options).unwrap();
            std::io::Write::write_all(&mut writer, bytes).unwrap();
        };
        add("bundle_structure.json", manifest.to_string().as_bytes());
        add(
            "printer/Imported Printer.json",
            printer.to_string().as_bytes(),
        );
        add(
            "process/Imported Process.json",
            process.to_string().as_bytes(),
        );
        for (name, bytes) in assets {
            add(name, bytes);
        }
        writer.finish().unwrap();
    }
    cursor.into_inner()
}
