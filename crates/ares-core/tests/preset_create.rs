use ares_core::{
    CloneFilamentPresetsRequest, FilamentCloneRow, FilamentCreateInput, clone_presets_for_filament,
    filament_alias_exists, filament_create_choices, filament_create_id, filament_create_id_step,
    filament_create_plan, filament_vendors_sorted,
};
use serde_json::json;

fn catalog() -> String {
    json!({"vendors":[{"id":"Sys","index":{"name":"Sys","version":"1","machine_model_list":[],"machine_list":[],"process_list":[],"filament_list":[{"name":"System PLA","sub_path":"filament/S.json"},{"name":"Bambu Support For PA/PET","sub_path":"filament/B.json"}]},"files":{"filament/S.json":{"type":"filament","name":"System PLA @Sys P","filament_settings_id":["System PLA @Sys P"],"version":"2.5.5.0","from":"system","inherits":"","filament_id":"GFSYS","filament_vendor":["Sys"],"filament_type":["PLA"],"compatible_printers":["Acme M 0.4 nozzle"]},"filament/B.json":{"type":"filament","name":"Bambu Support For PA/PET @BBL A1","filament_settings_id":["Bambu Support For PA/PET @BBL A1"],"version":"2.5.5.0","from":"system","inherits":"","filament_id":"GFB","filament_vendor":["Bambu Lab"],"filament_type":["PA/PET"],"compatible_printers":["Acme M 0.4 nozzle"]}}}],"imports":[{"profiles":[
        {"type":"machine","name":"Acme M 0.4 nozzle","printer_settings_id":"Acme M 0.4 nozzle","version":"2.5.5.0","from":"User","inherits":"","printer_model":"Acme M","printer_variant":"0.4","nozzle_diameter":["0.4"]},
        {"type":"machine","name":"Acme M 0.6 nozzle","printer_settings_id":"Acme M 0.6 nozzle","version":"2.5.5.0","from":"User","inherits":"","printer_model":"Acme M","printer_variant":"0.6","nozzle_diameter":["0.6"]},
        {"type":"machine","name":"Creality K1 (0.4 nozzle)","printer_settings_id":"Creality K1 (0.4 nozzle)","version":"2.5.5.0","from":"User","inherits":"","printer_model":"Creality K1","printer_variant":"0.4","nozzle_diameter":["0.4"]},
        {"type":"filament","name":"Acme PLA Pro @Acme M 0.4 nozzle","filament_settings_id":["Acme PLA Pro @Acme M 0.4 nozzle"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GFAC01","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Acme M 0.4 nozzle"]},
        {"type":"filament","name":"Acme PLA Pro @Creality K1 (0.4 nozzle)","filament_settings_id":["Acme PLA Pro @Creality K1 (0.4 nozzle)"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GFAC01","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Creality K1 (0.4 nozzle)"]},
        {"type":"filament","name":"Basic PLA @Acme M 0.6 nozzle","filament_settings_id":["Basic PLA @Acme M 0.6 nozzle"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GFAC02","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Acme M 0.6 nozzle"]},
        {"type":"filament","name":"Child PLA @Acme M 0.4 nozzle","filament_settings_id":["Child PLA @Acme M 0.4 nozzle"],"version":"2.5.5.0","from":"User","inherits":"Missing Parent","filament_id":"GFAC03","filament_type":["PLA"],"compatible_printers":["Acme M 0.4 nozzle"]},
        {"type":"filament","name":"Second Name @Acme M 0.4 nozzle","filament_settings_id":["Second Name @Acme M 0.4 nozzle"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GFAC01","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":["Acme M 0.4 nozzle"]}
    ]}]}).to_string()
}
#[test]
fn plan_validates_and_trims_only_ascii() {
    let plan = filament_create_plan(
        &catalog(),
        &FilamentCreateInput {
            vendor: " Acme ".into(),
            custom_vendor: true,
            filament_type: "PLA-AERO".into(),
            serial: " Pro ".into(),
            has_selection: true,
        },
    )
    .unwrap();
    assert_eq!(plan.preset_name, "Acme PLA Aero Pro");
    let nbsp = filament_create_plan(
        &catalog(),
        &FilamentCreateInput {
            vendor: "\u{00a0}".into(),
            custom_vendor: true,
            filament_type: "PLA".into(),
            serial: "S".into(),
            has_selection: true,
        },
    )
    .unwrap();
    assert_eq!(nbsp.vendor, "\u{00a0}");
    assert!(filament_alias_exists(&catalog(), "System PLA").unwrap());
    assert!(!filament_alias_exists(&catalog(), "Missing").unwrap());
    assert!(filament_alias_exists(&catalog(), "Bambu Support For PA/PET").unwrap());
    assert!(!filament_alias_exists(&catalog(), "PET").unwrap());
    assert_eq!(
        filament_vendors_sorted().iter().any(|v| v == "Polymaker"),
        true
    );
}
#[test]
fn id_searches_all_vendor_table_catalog_bytes_and_closure() {
    let c = catalog();
    assert_eq!(
        filament_create_id(&c, "", "Acme PLA Pro", || unreachable!()).unwrap(),
        "GFAC01"
    );
    let table = r#"[{"name":"Acme PLA New","filament_id":"GFNEW"}]"#;
    assert_eq!(
        filament_create_id(&c, table, "Acme PLA New", || unreachable!()).unwrap(),
        "GFNEW"
    );
    let first = filament_create_id(&c, "", "Acme PLA New", || unreachable!()).unwrap();
    assert_eq!(first, "Pd0a6a2d");
    let col = format!(
        "{{\"vendors\":[],\"imports\":[{{\"profiles\":[{{\"type\":\"filament\",\"name\":\"Other PLA @Acme M 0.4 nozzle\",\"filament_settings_id\":[\"Other PLA @Acme M 0.4 nozzle\"],\"version\":\"2.5.5.0\",\"from\":\"User\",\"inherits\":\"\",\"filament_id\":\"{first}\",\"filament_vendor\":[\"Acme\"],\"filament_type\":[\"PLA\"],\"compatible_printers\":[\"Acme M 0.4 nozzle\"]}}]}}]}}"
    );
    let mut times = ["2026_12_30_04_00_00", "2026_12_30_04_00_01"].into_iter();
    assert_eq!(
        filament_create_id(&col, "", "Acme PLA New", || times
            .next()
            .unwrap()
            .to_owned())
        .unwrap(),
        "Pfeb6d95"
    );
    assert_eq!(
        filament_create_id_step(&col, "", "Acme PLA New", None).unwrap(),
        None
    );
    assert_eq!(
        filament_create_id_step(&col, "", "Acme PLA New", Some("2026_12_30_04_00_00")).unwrap(),
        Some("Pfeb6d95".to_owned())
    );
    let unicode = "{\"vendors\":[],\"imports\":[{\"profiles\":[{\"type\":\"filament\",\"name\":\"拓竹PLA@X\",\"filament_settings_id\":[\"拓竹PLA@X\"],\"version\":\"2.5.5.0\",\"from\":\"User\",\"inherits\":\"\",\"filament_id\":\"GFU\",\"filament_vendor\":[\"U\"],\"filament_type\":[\"PLA\"],\"compatible_printers\":[\"Acme M 0.4 nozzle\"]}]}]}";
    assert_eq!(
        filament_create_id_step(unicode, "", "Other", None)
            .unwrap()
            .unwrap()
            .len(),
        8
    );
}
#[test]
fn choices_installed_system_per_name_fallback_and_nozzle_order() {
    let c = catalog();
    let w = filament_create_choices(&c, "PLA", &[]).unwrap();
    assert!(w.base.iter().all(|e| e.filament_id != "GFSYS"));
    assert_eq!(w.vendors, filament_vendors_sorted());
    assert_eq!(
        w.blocked_keys,
        vec![
            10, 13, 33, 35, 36, 37, 38, 40, 41, 42, 44, 46, 47, 59, 60, 62, 63, 64, 92, 94, 95,
            124, 126
        ]
    );
    assert_eq!(
        w.base.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(),
        ["Acme PLA Pro", "Basic PLA", "Second Name"]
    );
    let acme = w.base.iter().find(|e| e.label == "Acme PLA Pro").unwrap();
    assert_eq!(
        acme.printers
            .iter()
            .map(|r| r.printer.as_str())
            .collect::<Vec<_>>(),
        ["Acme M 0.4 nozzle", "Creality K1 (0.4 nozzle)"]
    );
    let with = filament_create_choices(&c, "PLA", &["System PLA @Sys P".to_owned()]).unwrap();
    assert!(with.base.iter().any(|e| e.label == "System PLA"));
    assert!(with.by_printer.iter().any(|e| {
        e.printer == "Acme M 0.4 nozzle"
            && e.presets
                .contains(&"Child PLA @Acme M 0.4 nozzle".to_owned())
    }));
}
#[test]
fn clones_return_rows_in_order_and_track_created_names() {
    let c = catalog();
    let req = CloneFilamentPresetsRequest {
        rows: vec![
            FilamentCloneRow {
                preset: "Acme PLA Pro @Acme M 0.4 nozzle".into(),
                compatible_printer: "Acme M 0.4 nozzle".into(),
                decision: "ask".into(),
            },
            FilamentCloneRow {
                preset: "Second Name @Acme M 0.4 nozzle".into(),
                compatible_printer: "Acme M 0.4 nozzle".into(),
                decision: "ask".into(),
            },
        ],
        name: "Acme PLA Pro".into(),
        filament_id: "P123".into(),
        vendor: "Acme".into(),
        filament_type: "PLA".into(),
    };
    let r = clone_presets_for_filament(&c, &req).unwrap();
    assert_eq!(r.rows.len(), 2);
    assert!(r.rows[0].taken.as_deref() == Some("Acme PLA Pro @Acme M 0.4 nozzle"));
    assert!(r.rows[1].taken.is_some());
    let mut req2 = req.clone();
    req2.rows[0].decision = "force".into();
    req2.rows[1].decision = "skip".into();
    let f = clone_presets_for_filament(&c, &req2).unwrap();
    assert_eq!(f.rows[0].document.as_ref().unwrap()["filament_id"], "P123");
    assert!(f.rows[1].skipped);
    let fresh = clone_presets_for_filament(
        &c,
        &CloneFilamentPresetsRequest {
            name: "New PLA".into(),
            rows: vec![FilamentCloneRow {
                preset: "Acme PLA Pro @Acme M 0.4 nozzle".into(),
                compatible_printer: "Acme M 0.4 nozzle".into(),
                decision: "ask".into(),
            }],
            filament_id: "P456".into(),
            vendor: "New".into(),
            filament_type: "ABS".into(),
        },
    )
    .unwrap();
    assert_eq!(
        fresh.rows[0].document.as_ref().unwrap()["filament_vendor"],
        json!(["New"])
    );
}

#[test]
fn printer_order_uses_float32_nozzle_distance() {
    let mut profiles = vec![
        json!({"type":"machine","name":"Acme M 0.4 nozzle","printer_settings_id":"Acme M 0.4 nozzle","version":"2.5.5.0","from":"User","inherits":"","printer_model":"Acme M","printer_variant":"0.4","nozzle_diameter":["0.4"]}),
    ];
    for nozzle in [
        "0.15", "0.2", "0.25", "0.3", "0.35", "0.5", "0.6", "0.75", "0.8", "1.0", "1.2", "1.75",
    ] {
        profiles.push(json!({
            "type":"machine","name":format!("Acme M {nozzle} nozzle"),
            "printer_settings_id":format!("Acme M {nozzle} nozzle"),
            "version":"2.5.5.0","from":"User","inherits":"","printer_model":"Acme M","printer_variant":nozzle,"nozzle_diameter":[nozzle]
        }));
    }
    profiles.push(json!({"type":"filament","name":"Acme PLA @Acme M 0.4 nozzle","filament_settings_id":["Acme PLA @Acme M 0.4 nozzle"],"version":"2.5.5.0","from":"User","inherits":"","filament_id":"GF1","filament_vendor":["Acme"],"filament_type":["PLA"],"compatible_printers":[]}));
    let c = json!({"vendors":[],"imports":[{"profiles":profiles}]}).to_string();
    let expected = [
        "Acme M 0.4 nozzle",
        "Acme M 0.35 nozzle",
        "Acme M 0.3 nozzle",
        "Acme M 0.5 nozzle",
        "Acme M 0.25 nozzle",
        "Acme M 0.2 nozzle",
        "Acme M 0.6 nozzle",
        "Acme M 0.15 nozzle",
        "Acme M 0.75 nozzle",
        "Acme M 0.8 nozzle",
        "Acme M 1.0 nozzle",
        "Acme M 1.2 nozzle",
        "Acme M 1.75 nozzle",
    ];
    let w = filament_create_choices(&c, "PLA", &[]).unwrap();
    assert_eq!(
        w.by_printer
            .iter()
            .map(|e| e.printer.as_str())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        w.base[0]
            .printers
            .iter()
            .map(|r| r.printer.as_str())
            .collect::<Vec<_>>(),
        expected
    );
}
