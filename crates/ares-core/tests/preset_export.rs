//! Preset bundle export (`ExportConfigsDialog`, `CreatePresetsDialog.cpp:3606-4480`)
//! and printer-bed asset import (`PresetBundle.cpp:2338-2538`).
//!
//! Failure inventory:
//! - choices leak hidden/system printers, drop user visibility, lose preset-list order, or group a
//!   user filament under the wrong base name/vendor;
//! - printer bundles include an incompatible filament/process, list entries in map order, omit or
//!   include bed assets against the checkbox/missing-file/extension rules, or fail to erase the
//!   seven host fields;
//! - printer presets export the stored user document instead of the complete resolved preset, or
//!   differ from `ConfigBase::save_to_json` in headers, key order, escaping, tabs or final newline;
//! - filament/process members lose the stored document bytes, change entry names, or manifest
//!   fields/order/offline id/time;
//! - ZIP entries use the wrong compression/level, carry directory entries, or ignore the caller
//!   local time;
//! - unknown or ineligible selected names are silently accepted, or malformed local time is used;
//! - bed import accepts `..`, wrong stems, unsupported extensions, missing members, non-object
//!   `printer_asset`, unknown printer keys, or attaches assets to non-printer/unknown presets,
//!   instead of skipping only the invalid entries.

use std::collections::BTreeMap;

use ares_core::{PresetExportKind, parse_preset_bundle};
use serde_json::{Value, json};
use zip::CompressionMethod;

#[path = "preset_export/support.rs"]
mod support;
use support::*;

#[test]
fn export_choices_use_preset_list_order_and_visibility() {
    let mut handle = handle();
    let choices = handle.preset_export_choices().unwrap();
    assert_eq!(choices.printers, ["My Printer", "No Bed Printer"]);
    assert_eq!(choices.filament_names, ["My PLA", "Other"]);
    assert_eq!(
        choices.process_printers,
        ["Printer One", "Printer Two", "Printer Three"]
    );

    let mut installed = BTreeMap::new();
    installed.insert(
        "FixtureVendor".to_owned(),
        BTreeMap::from([(
            "Model Two".to_owned(),
            ["0.4".to_owned()].into_iter().collect(),
        )]),
    );
    handle.set_installed_printers(installed);
    let choices = handle.preset_export_choices().unwrap();
    assert_eq!(choices.printers, ["My Printer", "No Bed Printer"]);
    assert_eq!(choices.process_printers, ["Printer Two"]);
}

#[test]
fn printer_bundle_has_complete_sanitized_printer_and_bed_assets() {
    let handle = handle();
    let mut request = make_request(
        PresetExportKind::PrinterBundle,
        &["My Printer", "No Bed Printer"],
    );
    request
        .bed_files
        .insert("/beds/texture.PNG".to_owned(), b"TEXTURE".to_vec());
    request
        .bed_files
        .insert("/beds/model.stl".to_owned(), b"MODEL".to_vec());
    request
        .bed_files
        .insert("/beds/ignored.bmp".to_owned(), b"BAD".to_vec());
    let archives = handle.export_preset_bundle(&request).unwrap();
    assert_eq!(archives.len(), 2);
    assert_eq!(archives[0].file_name, "My Printer.orca_printer");
    assert_eq!(archives[1].file_name, "No Bed Printer.orca_printer");

    let entries = archive(&archives[0].bytes);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.0.as_str())
            .collect::<Vec<_>>(),
        [
            "printer/My Printer.json",
            "filament/My PLA @Acme.json",
            "filament/My PLA Variant @Acme.json",
            "process/My Process.json",
            "bed/0/texture.PNG",
            "bed/0/model.stl",
            "bundle_structure.json"
        ]
    );
    let expected_time = zip::DateTime::from_date_and_time(2026, 12, 30, 12, 34, 56).unwrap();
    for (name, method, time, _) in &entries {
        assert_eq!(*method, CompressionMethod::Deflated, "{name}");
        assert_eq!(*time, Some(expected_time), "{name}");
    }
    let printer = String::from_utf8(entries[0].3.clone()).unwrap();
    assert!(
        printer.starts_with("{\n\t\"adaptive_bed_mesh_margin\": "),
        "{printer:.200}"
    );
    assert!(printer.ends_with('\n'));
    assert!(printer.contains("\n\t\"from\": \"User\",\n"));
    assert!(printer.contains("\n\t\"name\": \"My Printer\",\n"));
    assert!(printer.contains("\n\t\"version\": \"2.5.0.0\",\n"));
    assert!(!printer.contains("secret"));
    assert!(printer.contains("\n\t\"hotend_cooling_rate\": [\n\t\t\"3\"\n\t],\n"));
    assert!(printer.contains("\n\t\"bed_custom_texture\": \"/beds/texture.PNG\",\n"));
    assert!(printer.contains("\n\t\"bed_custom_model\": \"/beds/model.stl\",\n"));
    let value: Value = serde_json::from_str(&printer).unwrap();
    assert_eq!(value["printer_settings_id"], "My Printer");
    assert_eq!(value["inherits"], "Printer One");
    for key in [
        "print_host",
        "print_host_webui",
        "printhost_apikey",
        "printhost_cafile",
        "printhost_user",
        "printhost_password",
        "printhost_port",
    ] {
        assert!(value.get(key).is_none(), "{key}");
    }

    assert_eq!(
        entries[1].3,
        user_bytes(json!({
            "type": "filament", "from": "User", "name": "My PLA @Acme", "version": "2.5.0.0",
            "instantiation": "true", "filament_settings_id": "My PLA @Acme",
            "compatible_printers": ["Printer One"], "filament_type": ["PLA"],
            "filament_diameter": ["1.75"], "filament_max_volumetric_speed": ["12"]
        }))
    );
    assert_eq!(entries[4].3, b"TEXTURE");
    assert_eq!(entries[5].3, b"MODEL");
    let manifest: Value = serde_json::from_slice(&entries[6].3).unwrap();
    assert_eq!(manifest["bundle_id"], format!("offline_My Printer_{TIME}"));
    assert_eq!(manifest["bundle_type"], "printer config bundle");
    assert_eq!(manifest["printer_preset_name"], "My Printer");
    assert_eq!(manifest["version"], "");
    assert_eq!(
        manifest["printer_config"],
        json!(["printer/My Printer.json"])
    );
    assert_eq!(
        manifest["filament_config"],
        json!([
            "filament/My PLA @Acme.json",
            "filament/My PLA Variant @Acme.json"
        ])
    );
    assert_eq!(
        manifest["process_config"],
        json!(["process/My Process.json"])
    );
    assert_eq!(
        manifest["printer_asset"]["printer/My Printer.json"],
        json!({
            "bed_custom_texture": "bed/0/texture.PNG",
            "bed_custom_model": "bed/0/model.stl"
        })
    );

    let no_bed = archive(&archives[1].bytes);
    assert_eq!(
        no_bed
            .iter()
            .map(|entry| entry.0.as_str())
            .collect::<Vec<_>>(),
        [
            "printer/No Bed Printer.json",
            "filament/Other @Beta.json",
            "process/My Other Process.json",
            "bundle_structure.json"
        ]
    );
    let manifest: Value = serde_json::from_slice(&no_bed[3].3).unwrap();
    assert!(manifest.get("printer_asset").is_none());

    request.bed_files.clear();
    let without_bed = handle.export_preset_bundle(&request).unwrap();
    let entries = archive(&without_bed[0].bytes);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.0.as_str())
            .collect::<Vec<_>>(),
        [
            "printer/My Printer.json",
            "filament/My PLA @Acme.json",
            "filament/My PLA Variant @Acme.json",
            "process/My Process.json",
            "bundle_structure.json"
        ]
    );
}

#[test]
fn filament_bundle_and_presets_use_stored_documents() {
    let handle = handle();
    let mut request = make_request(PresetExportKind::FilamentBundle, &["My PLA", "Other"]);
    let archives = handle.export_preset_bundle(&request).unwrap();
    assert_eq!(
        archives
            .iter()
            .map(|archive| archive.file_name.as_str())
            .collect::<Vec<_>>(),
        ["My PLA.orca_filament", "Other.orca_filament"]
    );
    let entries = archive(&archives[0].bytes);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.0.as_str())
            .collect::<Vec<_>>(),
        [
            "Acme/My PLA @Acme.json",
            "Acme/My PLA Variant @Acme.json",
            "bundle_structure.json"
        ]
    );
    let manifest: Value = serde_json::from_slice(&entries[2].3).unwrap();
    assert_eq!(manifest["bundle_id"], format!("offline_My PLA_{TIME}"));
    assert_eq!(manifest["bundle_type"], "filament config bundle");
    assert_eq!(manifest["filament_name"], "My PLA");
    assert_eq!(
        manifest["printer_vendor"],
        json!([{
            "vendor": "Acme",
            "filament_path": ["Acme/My PLA @Acme.json", "Acme/My PLA Variant @Acme.json"]
        }])
    );
    assert_eq!(
        entries[0].3,
        user_bytes(json!({
            "type": "filament", "from": "User", "name": "My PLA @Acme", "version": "2.5.0.0",
            "instantiation": "true", "filament_settings_id": "My PLA @Acme",
            "compatible_printers": ["Printer One"], "filament_type": ["PLA"],
            "filament_diameter": ["1.75"], "filament_max_volumetric_speed": ["12"]
        }))
    );

    request = make_request(PresetExportKind::FilamentPresets, &["My PLA"]);
    let archives = handle.export_preset_bundle(&request).unwrap();
    assert_eq!(archives[0].file_name, "Filament presets.zip");
    let entries = archive(&archives[0].bytes);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.0.as_str())
            .collect::<Vec<_>>(),
        ["My PLA @Acme.json", "My PLA Variant @Acme.json"]
    );
}

#[test]
fn printer_and_process_preset_zips_use_resolved_printer_and_stored_process() {
    let handle = handle();
    let mut request = make_request(PresetExportKind::PrinterPresets, &["My Printer"]);
    let archives = handle.export_preset_bundle(&request).unwrap();
    assert_eq!(archives[0].file_name, "Printer presets.zip");
    let entries = archive(&archives[0].bytes);
    assert_eq!(entries[0].0, "My Printer.json");
    let printer = String::from_utf8(entries[0].3.clone()).unwrap();
    assert!(!printer.contains("print_host"));
    assert!(printer.contains("\"from\": \"User\""));
    assert!(printer.contains("\"hotend_cooling_rate\""));

    request = make_request(
        PresetExportKind::ProcessPresets,
        &["Printer One", "Printer Two"],
    );
    let archives = handle.export_preset_bundle(&request).unwrap();
    assert_eq!(archives[0].file_name, "Process presets.zip");
    let entries = archive(&archives[0].bytes);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.0.as_str())
            .collect::<Vec<_>>(),
        ["My Process.json", "My Other Process.json"]
    );
    assert_eq!(
        entries[0].3,
        user_bytes(json!({
            "type": "process", "from": "User", "name": "My Process", "version": "2.5.0.0",
            "instantiation": "true", "inherits": "System Process p1",
            "print_settings_id": "My Process", "layer_height": "0.25"
        }))
    );
}

#[test]
fn export_rejects_unknown_or_ineligible_names_and_bad_time() {
    let handle = handle();
    let mut request = make_request(PresetExportKind::PrinterBundle, &["Printer One"]);
    assert!(handle.export_preset_bundle(&request).is_err());
    request = make_request(PresetExportKind::PrinterBundle, &["Missing"]);
    assert!(handle.export_preset_bundle(&request).is_err());
    request = make_request(PresetExportKind::FilamentBundle, &["Missing"]);
    assert!(handle.export_preset_bundle(&request).is_err());
    request = make_request(PresetExportKind::ProcessPresets, &["My Printer"]);
    assert!(handle.export_preset_bundle(&request).is_err());
    request = make_request(PresetExportKind::ProcessPresets, &["Printer One"]);
    request.local_time = "not-a-time".to_owned();
    assert!(handle.export_preset_bundle(&request).is_err());
    request = make_request(PresetExportKind::PrinterPresets, &[]);
    request.local_time = TIME.to_owned();
    assert!(handle.export_preset_bundle(&request).unwrap().is_empty());
}

#[test]
fn import_reads_only_valid_printer_asset_files() {
    let printer = json!({
        "type": "machine", "name": "Imported Printer", "printer_settings_id": "Imported Printer",
        "version": "2.5.0.0"
    });
    let process = json!({
        "type": "process", "name": "Imported Process", "print_settings_id": "Imported Process",
        "version": "2.5.0.0"
    });
    let manifest = json!({
        "bundle_type": "printer config bundle",
        "printer_asset": {
            "printer/Imported Printer.json": {
                "bed_custom_texture": "bed/0/texture.SVG",
                "bed_custom_model": "bed/12/model.stl"
            },
            "printer/Missing.json": {
                "bed_custom_texture": "bed/0/texture.png"
            },
            "process/Imported Process.json": {
                "bed_custom_texture": "bed/0/texture.png"
            },
            "printer/Imported Printer.json.bad": {
                "bed_custom_texture": "bed/0/texture.png"
            }
        }
    });
    let invalid_cases = [
        ("bed/0/../texture.png", "bed_custom_texture"),
        ("bed/0/texture.bmp", "bed_custom_texture"),
        ("bed/0/Texture.png", "bed_custom_texture"),
        ("bed/x/texture.png", "bed_custom_texture"),
        ("bed/0/model.PNG", "bed_custom_model"),
        ("bed/0/texture.png", "bed_custom_model"),
        ("/bed/0/texture.png", "bed_custom_texture"),
    ];
    for (name, option) in invalid_cases {
        let mut manifest = manifest.clone();
        manifest["printer_asset"]["printer/Imported Printer.json"][option] = json!(name);
        let other = if option == "bed_custom_texture" {
            "bed_custom_model"
        } else {
            "bed_custom_texture"
        };
        manifest["printer_asset"]["printer/Imported Printer.json"][other] =
            json!("bed/99/missing.bin");
        let bytes = build_archive(
            &manifest,
            &printer,
            &process,
            &[("bed/0/texture.SVG", b"SVG"), ("bed/12/model.stl", b"STL")],
        );
        let parsed = parse_preset_bundle(&bytes, "fixture.orca_printer").unwrap();
        assert!(parsed.printer_assets().is_empty(), "{name}");
    }

    let bytes = build_archive(
        &manifest,
        &printer,
        &process,
        &[("bed/0/texture.SVG", b"SVG"), ("bed/12/model.stl", b"STL")],
    );
    let parsed = parse_preset_bundle(&bytes, "fixture.orca_printer").unwrap();
    let assets = parsed.printer_assets();
    assert_eq!(assets.len(), 1);
    let printer_assets = assets.get("Imported Printer").unwrap();
    assert_eq!(printer_assets.len(), 2);
    assert_eq!(printer_assets[0].option, "bed_custom_texture");
    assert_eq!(printer_assets[0].name, "bed/0/texture.SVG");
    assert_eq!(printer_assets[0].bytes, b"SVG");
    assert_eq!(printer_assets[1].option, "bed_custom_model");
    assert_eq!(printer_assets[1].name, "bed/12/model.stl");
    assert_eq!(printer_assets[1].bytes, b"STL");

    let missing = build_archive(
        &manifest,
        &printer,
        &process,
        &[("bed/0/texture.SVG", b"SVG")],
    );
    let parsed = parse_preset_bundle(&missing, "fixture.orca_printer").unwrap();
    assert_eq!(parsed.printer_assets()["Imported Printer"].len(), 1);
}

#[test]
fn presets_from_an_imported_bundle_are_not_user_export_choices() {
    let source = handle();
    let mut request = make_request(PresetExportKind::PrinterBundle, &["My Printer"]);
    request.local_time = TIME.to_owned();
    let archive_bytes = source.export_preset_bundle(&request).unwrap()[0]
        .bytes
        .clone();

    let mut target = ares_core::PresetCatalogHandle::new();
    target
        .add_vendor(&serde_json::to_vec(&vendor()).unwrap())
        .unwrap();
    target
        .add_import(&archive_bytes, "My Printer.orca_printer")
        .unwrap();
    let choices = target.preset_export_choices().unwrap();
    assert_eq!(choices.printers, Vec::<String>::new());
    assert_eq!(choices.filament_names, Vec::<String>::new());
    assert_eq!(choices.process_printers, Vec::<String>::new());
}

#[test]
fn fallback_export_writes_the_save_as_parent_diff_form() {
    let document = json!({
        "type": "process", "from": "User", "name": "My Process", "version": "2.5.0.0",
        "instantiation": "true", "inherits": "System Process p1",
        "print_settings_id": "My Process", "layer_height": "0.25"
    });
    let catalog = json!({
        "vendors": [vendor()],
        "imports": [{"profiles": [document]}]
    });
    let catalog_text = serde_json::to_string(&catalog).unwrap();
    let mut handle = ares_core::PresetCatalogHandle::from_json(&catalog_text).unwrap();
    let request = make_request(PresetExportKind::ProcessPresets, &["Printer One"]);
    let archives = handle.export_preset_bundle(&request).unwrap();
    let entries = archive(&archives[0].bytes);
    let exported = entries
        .iter()
        .find(|(name, _, _, _)| name == "My Process.json")
        .unwrap()
        .3
        .clone();
    let saved = ares_core::preset_save_as_with_options(
        &catalog_text,
        ares_core::PresetRef {
            kind: "process",
            name: "My Process",
        },
        "My Process",
        &ares_core::ConfigOverrides::default(),
        &ares_core::PresetSaveOptions {
            overwrite: true,
            ..ares_core::PresetSaveOptions::default()
        },
    )
    .unwrap();
    assert_eq!(exported, saved);
    assert!(
        exported.starts_with(b"{\n\t\"from\": \"User\",\n"),
        "{:?}",
        String::from_utf8_lossy(&exported)
    );
    assert!(exported.ends_with(b"\n"));
    let text = String::from_utf8(exported).unwrap();
    assert!(text.contains("\n\t\"inherits\": \"System Process p1\",\n"));
    assert!(text.contains("\n\t\"layer_height\": \"0.25\",\n"));
    assert!(!text.contains("\"type\""));
    let _ = &mut handle;
}
