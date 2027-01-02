//! ARD 0146: Ares 0.1.119 numbered the filament columns of a saved project once per slot, which OrcaSlicer refuses
//! (`PresetBundle.cpp:6549-6590`). Such a project opens with the columns of the presets it names, or not at all.

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlaterSession, ProfileSliceRequest, SliceError,
    import_three_mf,
};
use serde_json::json;

const SAVED: &[u8] = include_bytes!("../../../tests/parity/damaged-self-index/four-x1c.3mf");
const STANDARD: &str = "Direct Drive Standard";
const HIGH_FLOW: &str = "Direct Drive High Flow";
const PRESETS: [(&str, &str); 4] = [
    ("Bambu PLA Basic @BBL X1C", "220"),
    ("Bambu PETG HF @BBL X1C", "245"),
    ("Bambu ABS @BBL X1C", "270"),
    ("Bambu PLA Matte @BBL X1C", "220"),
];

/// The project's printer, process and filaments, the ABS with `abs` as its variants.
fn catalog(abs: &[&str]) -> String {
    let mut files = json!({
        "model.json": {"name": "Bambu Lab X1 Carbon", "nozzle_diameter": "0.4"},
        "printer.json": {"type": "machine", "name": "Bambu Lab X1 Carbon 0.4 nozzle", "from": "system", "instantiation": "true", "printer_model": "Bambu Lab X1 Carbon", "printer_variant": "0.4", "nozzle_diameter": ["0.4"], "printable_area": ["0x0", "256x0", "256x256", "0x256"]},
        "process.json": {"type": "process", "name": "0.20mm Standard @BBL X1C", "from": "system", "instantiation": "true", "layer_height": "0.2"}
    });
    let mut list = Vec::new();
    for (index, (name, temperature)) in PRESETS.into_iter().enumerate() {
        let variants = if name.contains("ABS") {
            abs
        } else {
            &[STANDARD, HIGH_FLOW]
        };
        let path = format!("filament{index}.json");
        files[&path] = json!({
            "type": "filament", "name": name, "from": "system", "instantiation": "true",
            "filament_extruder_variant": variants,
            "nozzle_temperature": vec![temperature; variants.len()],
        });
        list.push(json!({"sub_path": path}));
    }
    json!({"vendors": [{
        "id": "BBL",
        "index": {
            "name": "BBL",
            "machine_model_list": [{"name": "Bambu Lab X1 Carbon", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": list
        },
        "files": files
    }], "imports": []})
    .to_string()
}

async fn open(catalog: &str) -> Result<PlaterSession, SliceError> {
    let imported = import_three_mf(
        SAVED,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        ProfileSliceRequest {
            filename: "four-x1c.3mf",
            catalog_json: catalog,
            selection_json: r#"{"from_project":true,"load_and_select":"always"}"#,
            plate: None,
            overrides: &ConfigOverrides::default(),
            placement: Placement::None,
        },
    )
    .await?;
    PlaterSession::from_import_with_presets(imported, "four-x1c.3mf", catalog, &[])
}

#[tokio::test]
async fn every_slot_gets_the_columns_of_its_preset() {
    let session = open(&catalog(&[STANDARD, HIGH_FLOW])).await.unwrap();
    let settings = session.project().settings();
    let filament = serde_json::to_value(&settings.filament).unwrap();
    assert_eq!(
        filament["nozzle_temperature"],
        json!(["220", "220", "245", "245", "270", "270", "220", "220"])
    );
    let project = serde_json::to_value(&settings.project).unwrap();
    assert_eq!(
        project["filament_self_index"],
        json!(["1", "1", "2", "2", "3", "3", "4", "4"])
    );
    let replaced = session
        .project()
        .config_substitutions()
        .iter()
        .map(|entry| (&*entry.key, &*entry.old_value, &*entry.new_value))
        .collect::<Vec<_>>();
    assert_eq!(
        replaced,
        [("filament_self_index", "1,2,3,4", "1,1,2,2,3,3,4,4")]
    );
}

#[tokio::test]
async fn columns_of_other_presets_stay_refused() {
    let known = catalog(&[STANDARD, HIGH_FLOW]);
    for (case, catalog) in [
        ("other variants", catalog(&[HIGH_FLOW, STANDARD])),
        ("other count", catalog(&[STANDARD])),
        (
            "unknown preset",
            known.replace("Bambu ABS @BBL X1C", "Another ABS"),
        ),
    ] {
        let error = open(&catalog).await.err().map(|error| error.to_string());
        assert!(
            error
                .as_deref()
                .is_some_and(|text| text.contains("filament variant and self-index counts differ")),
            "{case}: {error:?}"
        );
    }
}
