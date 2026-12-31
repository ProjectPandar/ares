//! `PresetBundle::resolve_vendor_preset` (`PresetBundle.cpp:8108-8290`) completes a vendor preset level by level: the
//! parent's variant vectors are already extended (`:8183`) when its child inherits them. The window slice of a Namma
//! printer with two nozzles shows it in the exported hotend rates.

use std::{fs, path::Path};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, ProfileSliceRequest,
    SlicerContext, slice_with_profiles,
};
use serde_json::{Value, json};

fn read_json(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap();
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).unwrap()
}

fn vendor(name: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let index = read_json(&root.join(format!("{name}.json")));
    let files: serde_json::Map<String, Value> = [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ]
    .into_iter()
    .flat_map(|list| index[list].as_array().into_iter().flatten())
    .map(|entry| {
        let path = entry["sub_path"].as_str().unwrap();
        (path.to_owned(), read_json(&root.join(name).join(path)))
    })
    .collect();
    json!({"id": name, "index": index, "files": files})
}

#[tokio::test(flavor = "current_thread")]
async fn a_child_preset_inherits_the_completed_variant_vectors_of_its_parent() {
    let catalog = json!({
        "vendors": [vendor("OrcaFilamentLibrary"), vendor("Namma")],
        "imports": [],
    })
    .to_string();
    let selection = json!({
        "machine": "Namma ANA 600X 1.0 nozzle - MIRROR MODE",
        "process": "0.40mm Standard @Namma ANA 600X 1.0 nozzle",
        "filaments": [
            "Bambu PLA Impact @System",
            "Namma N-TPU @Namma ANA 600X",
            "Generic EVA @System",
            "Goofoo PP-CF @System",
        ],
    })
    .to_string();
    let gcode = slice_with_profiles(
        include_bytes!("../../../tests/parity/cube10.stl"),
        GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "cube10.stl",
            catalog_json: &catalog,
            selection_json: &selection,
            plate: None,
            overrides: &ConfigOverrides::default(),
            placement: Placement::Center,
        }),
        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let text = String::from_utf8(gcode).unwrap();
    for expected in ["; hotend_cooling_rate = 2,2", "; hotend_heating_rate = 2,2"] {
        assert!(text.lines().any(|line| line == expected), "{expected}");
    }
}
