//! WASM boundary for the preset bundle import and compatibility filtering
//! exports: errors carry the core message; valid inputs pass through.

#[test]
fn parse_preset_bundle_round_trips_json() {
    let preset = serde_json::json!({
        "type": "process",
        "name": "P",
        "print_settings_id": "GP1",
        "version": "1.0.0.0"
    });
    let parsed =
        ares_wasm::parse_preset_bundle_json(preset.to_string().as_bytes(), "p.json").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&parsed).unwrap();
    assert_eq!(parsed["profiles"][0]["name"], "P");
}

#[test]
fn parse_preset_bundle_surfaces_core_error() {
    let error = ares_wasm::parse_preset_bundle_json(b"[", "p.json").unwrap_err();
    assert!(error.contains("invalid"), "{error}");
}

#[test]
fn filter_compatible_presets_rejects_unknown_printer() {
    let catalog = serde_json::json!({"vendors": [], "imports": []}).to_string();
    let error = ares_wasm::filter_compatible_presets_json(&catalog, "missing", None).unwrap_err();
    assert!(
        error.contains("printer preset 'missing' was not found"),
        "{error}"
    );
}

/// Failure inventory for batched config value codecs and single-buffer `PresetCatalog`:
/// 1. Empty batches fail or drop JSON array brackets.
/// 2. Vector, point, nullable, bool, or numeric entries drift from per-key `decode`/`encode`.
/// 3. Error reporting loses the `<key> = <value>: <reason>` prefix expected by worker callers.
/// 4. `PresetCatalog` single-buffer `CatalogJson` corrupts JSON boundaries across interleaved
///    `add_vendor_json` / `add_import_json` calls, UTF-8 BOM prefixes, or post-`from_json_str` mutations.
#[test]
fn batched_config_codecs_preserve_round_trip_and_entry_error_prefixes() {
    assert_eq!(ares_wasm::decode_config_values_text("[]").unwrap(), "[]");
    assert_eq!(ares_wasm::encode_config_values_text("[]").unwrap(), "[]");

    let entries = serde_json::json!([
        ["layer_height", "0.2"],
        ["spiral_mode", "1"],
        ["wipe_tower_x", "165"],
        ["printable_area", "0x0,256x0,256x256,0x256"],
        ["filament_retract_lift_above", "0,nil"]
    ])
    .to_string();
    let decoded = ares_wasm::decode_config_values_text(&entries).unwrap();
    let values: Vec<serde_json::Value> = serde_json::from_str(&decoded).unwrap();
    assert_eq!(values[0], serde_json::json!(0.2));
    assert_eq!(values[1], serde_json::json!(true));
    assert_eq!(
        values[3],
        serde_json::json!([[0.0, 0.0], [256.0, 0.0], [256.0, 256.0], [0.0, 256.0]])
    );
    assert_eq!(values[4], serde_json::json!([0.0, null]));

    let encode_input = serde_json::json!([
        ["layer_height", values[0]],
        ["spiral_mode", values[1]],
        ["wipe_tower_x", values[2]],
        ["printable_area", values[3]],
        ["filament_retract_lift_above", values[4]]
    ])
    .to_string();
    let encoded: Vec<String> =
        serde_json::from_str(&ares_wasm::encode_config_values_text(&encode_input).unwrap())
            .unwrap();
    assert_eq!(
        encoded,
        ["0.2", "1", "165", "0x0,256x0,256x256,0x256", "0,nil"]
    );

    let decode_err =
        ares_wasm::decode_config_values_text(r#"[["layer_height","0.2"],["no_such_key","1"]]"#)
            .unwrap_err();
    assert!(
        decode_err.starts_with(r#"no_such_key = "1": "#),
        "{decode_err}"
    );

    let encode_err =
        ares_wasm::encode_config_values_text(r#"[["spiral_mode",true],["spiral_mode","bad"]]"#)
            .unwrap_err();
    assert!(
        encode_err.starts_with(r#"spiral_mode = "bad": "#),
        "{encode_err}"
    );
}

#[test]
fn preset_catalog_single_buffer_preserves_interleaved_vendors_and_imports() {
    let import_a =
        br#"{"type":"process","name":"Proc A","print_settings_id":"Proc A","version":"1.0.0.0"}"#;
    let import_b =
        br#"{"type":"process","name":"Proc B","print_settings_id":"Proc B","version":"1.0.0.0"}"#;
    let vendor_with_bom = b"\xef\xbb\xbf{\"id\":\"V1\",\"index\":{\"name\":\"V1\"},\"files\":{}}";
    let vendor_b = br#"{"id":"V2","index":{"name":"V2"},"files":{}}"#;

    // Interleave import -> BOM vendor -> import -> vendor, plus post-`from_json_str` import.
    let mut catalog = ares_wasm::PresetCatalog::new();
    catalog.add_import_json(import_a, "a.json").unwrap();
    catalog.add_vendor_json(vendor_with_bom).unwrap();
    catalog.add_import_json(import_b, "b.json").unwrap();
    catalog.add_vendor_json(vendor_b).unwrap();
    assert!(catalog.process_name_taken("Proc A"));
    assert!(catalog.process_name_taken("Proc B"));
    catalog.load_preset_bundle_json().unwrap();

    let mut from_raw = ares_wasm::PresetCatalog::from_json_str(
        r#"  { "imports" : [] , "vendors" : [] }  "#.to_owned(),
    )
    .unwrap();
    from_raw.add_import_json(import_a, "a.json").unwrap();
    from_raw.add_vendor_json(vendor_b).unwrap();
    assert!(from_raw.process_name_taken("Proc A"));
    from_raw.load_preset_bundle_json().unwrap();
}

#[test]
fn preset_catalog_from_json_with_bom_supports_subsequent_mutations() {
    let import_a =
        br#"{"type":"process","name":"Proc BOM","print_settings_id":"Proc BOM","version":"1.0.0.0"}"#;
    let vendor_a = br#"{"id":"VBom","index":{"name":"VBom"},"files":{}}"#;

    let mut with_vendor =
        ares_wasm::PresetCatalog::from_json_str("\u{feff}{\"vendors\":[],\"imports\":[]}".into())
            .unwrap();
    with_vendor.add_vendor_json(vendor_a).unwrap();
    with_vendor.load_preset_bundle_json().unwrap();

    let mut with_import =
        ares_wasm::PresetCatalog::from_json_str("\u{feff}{\"vendors\":[],\"imports\":[]}".into())
            .unwrap();
    with_import.add_import_json(import_a, "bom.json").unwrap();
    assert!(with_import.process_name_taken("Proc BOM"));
    with_import.load_preset_bundle_json().unwrap();
}
