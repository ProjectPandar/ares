//! Vendor bundle preset scope and per-level normalization
//! (`PresetBundle.cpp:8108-8290`).

use std::{fs, path::Path};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, ProfileSliceRequest,
    SlicerContext, slice_with_profiles,
};
use serde_json::{Value, json};

const MACHINE: &str = "Phrozen Arco 0.4 nozzle";
const PROCESS: &str = "0.20mm Standard @Phrozen Arco 0.4 nozzle";
const FILAMENT: &str = "Generic PLA @Phrozen Arco 0.4 nozzle";

fn profiles_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles")
}

fn vendor(name: &str, marker: &str) -> Value {
    let root = profiles_root();
    let bytes = fs::read(root.join(format!("{name}.json"))).unwrap();
    let index: Value =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).unwrap();
    let mut files = serde_json::Map::new();
    for list in [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ] {
        for entry in index[list].as_array().into_iter().flatten() {
            let sub = entry["sub_path"].as_str().unwrap();
            let bytes = fs::read(root.join(name).join(sub)).unwrap();
            let mut file: Value =
                serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
                    .unwrap();
            if let Some(fields) = file.as_object_mut()
                && fields.contains_key("from")
            {
                fields.insert("from".to_owned(), Value::String(marker.to_owned()));
            }
            files.insert(sub.to_owned(), file);
        }
    }
    json!({"id": name, "index": index, "files": files})
}

fn catalog(vendors: &[&str], marker: &str) -> String {
    let items: Vec<Value> = vendors.iter().map(|name| vendor(name, marker)).collect();
    json!({"vendors": items, "imports": []}).to_string()
}

async fn slice(
    vendors: &[&str],
    marker: &str,
    machine: &str,
    process: &str,
    filaments: &[&str],
) -> Vec<u8> {
    let catalog_json = catalog(vendors, marker);
    let selection = json!({
        "machine": machine,
        "process": process,
        "filaments": filaments,
    })
    .to_string();
    let input =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/cube10.stl"))
            .unwrap();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "cube10.stl",
        catalog_json: &catalog_json,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::Center,
    };
    slice_with_profiles(
        &input,
        GuiProfileSliceRequest(request),
        GenerationMetadata::deterministic(2026, 12, 31, 0, 0, 0),
        SlicerContext::new(0),
    )
    .await
    .expect("vendor catalog slices")
}

#[tokio::test(flavor = "current_thread")]
async fn vendor_bundle_capital_system_from_slices_like_lowercase_system() {
    let args = (
        &["OrcaFilamentLibrary", "Phrozen"][..],
        MACHINE,
        PROCESS,
        &[FILAMENT][..],
    );
    let system = slice(args.0, "system", args.1, args.2, args.3).await;
    let capital = slice(args.0, "System", args.1, args.2, args.3).await;
    assert_eq!(system, capital);
}

#[tokio::test(flavor = "current_thread")]
async fn vendor_parent_variant_vectors_are_visible_to_child_like_native() {
    let gcode = slice(
        &["OrcaFilamentLibrary", "Namma"],
        "system",
        "Namma ANA 600X 1.0 nozzle - MIRROR MODE",
        "0.40mm Standard @Namma ANA 600X 1.0 nozzle",
        &[
            "Bambu PLA Impact @System",
            "Namma N-TPU @Namma ANA 600X",
            "Generic EVA @System",
            "Goofoo PP-CF @System",
        ],
    )
    .await;
    let text = String::from_utf8(gcode).unwrap();
    for line in ["; hotend_cooling_rate = 2,2", "; hotend_heating_rate = 2,2"] {
        assert!(
            text.lines().any(|item| item == line),
            "window missing {line}"
        );
    }
}
