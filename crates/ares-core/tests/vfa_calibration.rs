//! `VFA_Test_Dlg::on_start` layer-height/end-speed decision table
//! (`calib_dlg.cpp:893-1026`), using composed preset settings and the
//! compatible process layer heights.

use ares_core::{
    ConfigOverrides, PresetCatalogHandle, PresetEdit, ProfileKind, VfaAdjustment, VfaClampQuestion,
    VfaDialogParams, vfa_adjustment,
};
use serde_json::{Value, json};

const PRINTER: &str = "TestPrinter";
const PROCESS: &str = "0.20mm @TestPrinter";
const FILAMENT: &str = "Test PLA";

fn vendor() -> Value {
    let processes = [
        ("p012", "0.12mm @TestPrinter", "0.12"),
        ("p016", "0.16mm @TestPrinter", "0.16"),
        ("p020", PROCESS, "0.20"),
        ("p024", "0.24mm @TestPrinter", "0.24"),
        ("p028", "0.28mm @TestPrinter", "0.28"),
        ("p020b", "0.20mm Duplicate @TestPrinter", "0.20"),
    ];
    let entries: Vec<Value> = processes
        .iter()
        .map(|(key, name, _)| json!({"name": name, "sub_path": format!("{key}.json")}))
        .collect();
    let mut files = json!({
        "model.json": {"type": "machine_model", "name": "TestModel", "nozzle_diameter": "0.4"},
        "machine.json": {
            "type": "machine",
            "name": PRINTER,
            "from": "system",
            "instantiation": "true",
            "printer_model": "TestModel",
            "printer_variant": "0.4",
            "nozzle_diameter": ["0.4"],
            "min_layer_height": ["0.08"],
            "max_layer_height": ["0.32"],
            "printable_area": ["0x0", "220x0", "220x220", "0x220"],
            "printable_height": "250",
            "default_print_profile": PROCESS,
        },
        "filament.json": {
            "type": "filament",
            "name": FILAMENT,
            "from": "system",
            "instantiation": "true",
            "filament_diameter": [1.75],
            "filament_max_volumetric_speed": ["12"],
        },
    });
    for (key, name, layer_height) in processes {
        files[format!("{key}.json")] = json!({
            "type": "process",
            "name": name,
            "from": "system",
            "instantiation": "true",
            "compatible_printers": [PRINTER],
            "layer_height": layer_height,
            "outer_wall_line_width": "0.45",
            "line_width": "0.45",
        });
    }
    json!({
        "id": "TestVendor",
        "index": {
            "name": "TestVendor",
            "machine_model_list": [{"name": "TestModel", "sub_path": "model.json"}],
            "machine_list": [{"name": PRINTER, "sub_path": "machine.json"}],
            "process_list": entries,
            "filament_list": [{"name": FILAMENT, "sub_path": "filament.json"}],
        },
        "files": files,
    })
}

fn catalog() -> PresetCatalogHandle {
    let mut catalog = PresetCatalogHandle::new();
    catalog.add_vendor(vendor().to_string().as_bytes()).unwrap();
    catalog
}

fn edit(kind: ProfileKind, name: &str, overrides: &str) -> PresetEdit {
    PresetEdit {
        kind,
        name: name.to_owned(),
        overrides: ConfigOverrides::from_json(overrides.as_bytes()).unwrap(),
    }
}

fn params(start: f64, end: f64, step: f64, resize: bool, auto_adjust: bool) -> VfaDialogParams {
    VfaDialogParams {
        start,
        end,
        step,
        resize,
        auto_adjust,
    }
}

fn resolve(
    catalog: &PresetCatalogHandle,
    params: VfaDialogParams,
    edits: Vec<PresetEdit>,
) -> VfaAdjustment {
    let overrides = ConfigOverrides::from_json(b"{}")
        .unwrap()
        .with_preset_edits(edits);
    let selection = json!({
        "process": PROCESS,
        "machine": PRINTER,
        "filaments": [FILAMENT],
    })
    .to_string();
    vfa_adjustment(catalog, &selection, &overrides, params).unwrap()
}

fn info_text(end: &str, max_vol: &str, default_lh: &str, chosen: &str) -> String {
    format!(
        "The end speed ({end} mm/s) exceeds the filament's maximum volumetric speed ({max_vol} mm³/s) at the default layer height ({default_lh} mm).\n\nThe layer height has been reduced to {chosen} mm (a value used by this printer's profiles) so the tower can reach the requested speed."
    )
}

fn clamp_text(end: &str, max_vol: &str, limit: &str, question: &str) -> String {
    format!(
        "The end speed ({end} mm/s) exceeds the filament's maximum volumetric speed ({max_vol} mm³/s), which limits the outer wall to about {limit} mm/s at this line width and layer height.\nSpeeds above this will be clamped, so the upper blocks of the tower will not print at the requested speed.\n\n{question}"
    )
}

#[test]
fn vfa_dialog_decision_table() {
    let catalog = catalog();
    let auto_off = r#"Enable "Auto-adjust" to fix this automatically, or continue anyway?"#;
    let scale_off = r#"Enable "Auto-scale for nozzle" and "Auto-adjust" to fix this automatically, or continue anyway?"#;
    let cases: Vec<(&str, VfaDialogParams, Vec<PresetEdit>, VfaAdjustment)> = vec![
        (
            "nothing to do",
            params(40.0, 120.0, 10.0, true, true),
            vec![],
            VfaAdjustment::Nothing,
        ),
        (
            "layer height reduced",
            params(40.0, 200.0, 10.0, true, true),
            vec![],
            VfaAdjustment::LayerHeightReduced {
                layer_height: 0.12,
                text: info_text("200", "12.0", "0.20", "0.12"),
            },
        ),
        (
            "layer height and end speed lowered",
            params(40.0, 1000.0, 10.0, true, true),
            vec![],
            VfaAdjustment::LayerHeightAndEndLowered {
                layer_height: 0.12,
                end: 230.0,
                text: "Even at the smallest layer height used by this printer's profiles (0.12 mm) the end speed (1000 mm/s) exceeds the filament's maximum volumetric speed (12.0 mm³/s).\n\nThe layer height will be set to 0.12 mm and the end speed lowered to 230 mm/s.\n\nContinue?".to_owned(),
            },
        ),
        (
            "auto-adjust off",
            params(40.0, 200.0, 10.0, true, false),
            vec![],
            VfaAdjustment::SpeedClamped {
                question: VfaClampQuestion::EnableAutoAdjust,
                text: clamp_text("200", "12.0", "147", auto_off),
            },
        ),
        (
            "auto-scale off",
            params(40.0, 200.0, 10.0, false, true),
            vec![],
            VfaAdjustment::SpeedClamped {
                question: VfaClampQuestion::EnableAutoScaleAndAutoAdjust,
                text: clamp_text("200", "12.0", "147", scale_off),
            },
        ),
        (
            "no compatible layer height",
            params(40.0, 200.0, 10.0, true, true),
            vec![edit(
                ProfileKind::Machine,
                PRINTER,
                r#"{"min_layer_height":"0.30"}"#,
            )],
            VfaAdjustment::SpeedClamped {
                question: VfaClampQuestion::ContinueAnyway,
                text: clamp_text("200", "12.0", "147", "Continue anyway?"),
            },
        ),
        (
            "line width in percent",
            params(40.0, 180.0, 10.0, true, false),
            vec![edit(
                ProfileKind::Process,
                PROCESS,
                r#"{"outer_wall_line_width":"120%"}"#,
            )],
            VfaAdjustment::SpeedClamped {
                question: VfaClampQuestion::EnableAutoAdjust,
                text: clamp_text("180", "12.0", "137", auto_off),
            },
        ),
        (
            "max layer height zero means no ceiling",
            params(40.0, 200.0, 10.0, true, true),
            vec![edit(
                ProfileKind::Machine,
                PRINTER,
                r#"{"max_layer_height":"0"}"#,
            )],
            VfaAdjustment::LayerHeightReduced {
                layer_height: 0.12,
                text: info_text("200", "12.0", "0.20", "0.12"),
            },
        ),
        (
            "duplicate compatible layer height",
            params(40.0, 200.0, 10.0, true, true),
            vec![],
            VfaAdjustment::LayerHeightReduced {
                layer_height: 0.12,
                text: info_text("200", "12.0", "0.20", "0.12"),
            },
        ),
    ];
    for (label, input, edits, expected) in cases {
        assert_eq!(resolve(&catalog, input, edits), expected, "{label}");
    }
}
