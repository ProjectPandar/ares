use std::{fs, io::Read};

use serde_json::{Value, json};

use super::{input, support::Case};

const REMOVED: [(&str, &str); 7] = [
    ("print_host", "printer.invalid"),
    ("print_host_webui", "https://printer.invalid/ui"),
    ("printhost_apikey", "fixture-key"),
    ("printhost_cafile", "fixture-ca.pem"),
    ("printhost_user", "fixture-user"),
    ("printhost_password", "fixture-password"),
    ("printhost_port", "12345"),
];

#[tokio::test]
async fn saved_3mf_keeps_default_print_host_flags() {
    secure_save("secure-save-default", false).await;
}

#[tokio::test]
async fn saved_3mf_keeps_configured_flags_but_omits_private_host_fields() {
    secure_save("secure-save-configured", true).await;
}

async fn secure_save(label: &str, configured: bool) {
    let settings = json!({
        "print_settings_id": "Current Process", "printer_settings_id": "Current Printer",
        "filament_settings_id": ["Current Filament"], "filament_ids": ["GFL99"],
        "filament_colour": ["#F2754E"], "filament_diameter": ["1.75"], "nozzle_diameter": ["0.4"],
        "filament_self_index": ["1"], "filament_extruder_variant": ["Direct Drive Standard"],
        "layer_height": "0.27", "wall_loops": "3", "nozzle_temperature": ["219"],
        "filament_cost": ["17"], "printer_notes": "saved printer",
        "different_settings_to_system": ["layer_height;wall_loops", "nozzle_temperature;filament_cost", "printer_notes"]
    });
    let Some(case) = Case::with_catalog(label, settings, catalog(configured)) else {
        return;
    };
    let native = &case.native["projects"][0]["result"];
    let reference = native["full_fff_config"].as_str().unwrap();
    let native_config: Value = serde_json::from_str(reference).unwrap();
    let (authorization, ignore_revoke) = if configured {
        ("user", "1")
    } else {
        ("key", "0")
    };
    assert_eq!(native["printer"]["selected"]["name"], "Current Printer");
    assert_eq!(native_config["printhost_authorization_type"], authorization);
    assert_eq!(native_config["printhost_ssl_ignore_revoke"], ignore_revoke);
    for (key, value) in REMOVED {
        if configured {
            assert_eq!(
                native["printer"]["edited"]["config"][key]["serialized"], value,
                "{key}"
            );
        }
        assert!(native_config.get(key).is_none(), "Native leaked {key}");
    }
    fs::write(case.artifact("native-project_settings.config"), reference).unwrap();
    // The probe serializes without the capability resolver the GUI installs, which
    // erases a manifest that resolves nothing (Config.cpp:1596-1601).
    const EMPTY_MANIFEST: &str = "\t\"plugins\": [],\n";
    assert_eq!(
        reference.matches(EMPTY_MANIFEST).count(),
        1,
        "Native's empty manifest"
    );
    // It has no sidebar either, which holds two empty AMS tables (Plater.cpp:1526-1535,
    // PresetBundle.cpp:6145).
    const NO_AMS: &str = "\t\"extruder_ams_count\": [],\n";
    assert_eq!(reference.matches(NO_AMS).count(), 1, "Native's AMS tables");
    let reference = reference.replacen(EMPTY_MANIFEST, "", 1).replacen(
        NO_AMS,
        "\t\"extruder_ams_count\": [\n\t\t\"1#0|4#0\",\n\t\t\"1#0|4#0\"\n\t],\n",
        1,
    );

    let session = case.open_session().await.unwrap();
    let saved = ares_core::export_project_3mf(session.project()).unwrap();
    fs::write(case.artifact("saved.3mf"), &saved).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    let mut actual = Vec::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_end(&mut actual)
        .unwrap();
    fs::write(case.artifact("ares-project_settings.config"), &actual).unwrap();
    let ares_config: Value = serde_json::from_slice(&actual).unwrap();
    for (key, _) in REMOVED {
        assert!(ares_config.get(key).is_none(), "Ares leaked {key}");
    }
    assert!(
        actual == reference.as_bytes(),
        "raw project_settings.config differs; see {}",
        case.artifact("saved.3mf").display()
    );
}

fn catalog(configured: bool) -> Value {
    let process = json!({
        "type": "process", "name": "Current Process", "from": "system", "instantiation": "true",
        "version": "02.05.00.00", "layer_height": "0.20", "wall_loops": "2"
    });
    let mut printer = json!({
        "type": "machine", "name": "Current Printer", "from": "system", "instantiation": "true",
        "version": "02.05.00.00", "printer_technology": "FFF", "printer_model": "Acme M",
        "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printer_notes": "catalog printer"
    });
    if configured {
        for (key, value) in REMOVED {
            printer[key] = json!(value);
        }
        printer["printhost_authorization_type"] = json!("user");
        printer["printhost_ssl_ignore_revoke"] = json!("1");
    }
    let filament = json!({
        "type": "filament", "name": "Current Filament", "from": "system", "instantiation": "true",
        "version": "02.05.00.00", "filament_id": "GFL99", "nozzle_temperature": ["231"],
        "filament_cost": ["24"], "filament_diameter": ["1.75"]
    });
    let mut catalog = input::catalog(&[process, printer, filament], &[]);
    let vendor = &mut catalog["vendors"][0];
    vendor["index"]["machine_model_list"] =
        json!([{"name": "Acme M", "sub_path": "machine/model.json"}]);
    vendor["files"]["machine/model.json"] = json!({
        "type": "machine_model", "name": "Acme M", "model_id": "Acme M", "nozzle_diameter": "0.4",
        "machine_tech": "FFF", "family": "Acme", "url": "", "bed_model": "", "bed_texture": "",
        "default_materials": ""
    });
    catalog
}
