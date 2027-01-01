//! A selection catalog carries the selected printer, process and filament
//! documents with their parent chains and compatibility documents, and slices
//! every plate byte-for-byte like the full catalog.

use std::fs;
use std::path::{Path, PathBuf};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement, PlaterSession,
    PresetCatalogHandle, ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde::Deserialize;

const FROM_PROJECT: &str = r#"{"from_project":true,"load_and_select":"always"}"#;
const USER_FILAMENT: &str = r#"{"type":"filament","name":"My User PLA","inherits":"Generic PLA @Creality","from":"User","instantiation":"true","temperature":"215"}"#;
const USER_SELECTION: &str = r#"{"machine":"Creality Ender-3 0.4 nozzle","process":"0.20mm Standard @Creality Ender3 0.4","filaments":["My User PLA","My User PLA"]}"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[derive(Deserialize)]
struct Entry {
    sub_path: String,
}

#[derive(Deserialize)]
struct VendorLists {
    #[serde(default)]
    machine_model_list: Vec<Entry>,
    #[serde(default)]
    process_list: Vec<Entry>,
    #[serde(default)]
    filament_list: Vec<Entry>,
    #[serde(default)]
    machine_list: Vec<Entry>,
}

fn vendor_json(id: &str) -> String {
    let root = repo_root().join("OrcaSlicer/resources/profiles");
    let index = fs::read_to_string(root.join(format!("{id}.json"))).unwrap();
    let lists: VendorLists = serde_json::from_str(&index).unwrap();
    let files = [
        lists.machine_model_list,
        lists.process_list,
        lists.filament_list,
        lists.machine_list,
    ]
    .into_iter()
    .flatten()
    .map(|Entry { sub_path }| {
        let file = fs::read_to_string(root.join(id).join(&sub_path)).unwrap();
        format!("{}:{file}", serde_json::to_string(&sub_path).unwrap())
    })
    .collect::<Vec<_>>()
    .join(",");
    format!(
        r#"{{"id":{},"index":{index},"files":{{{files}}}}}"#,
        serde_json::to_string(id).unwrap()
    )
}

fn catalog_json(user_filament: bool) -> String {
    let vendors = ["OrcaFilamentLibrary", "BBL", "Creality"]
        .map(vendor_json)
        .join(",");
    let imports = if user_filament {
        format!(r#"[{{"profiles":[{USER_FILAMENT}]}}]"#)
    } else {
        "[]".to_owned()
    };
    format!(r#"{{"vendors":[{vendors}],"imports":{imports}}}"#)
}

fn request<'a>(
    catalog: &'a str,
    selection: &'a str,
    plate: Option<u32>,
    overrides: &'a ConfigOverrides,
) -> ProfileSliceRequest<'a> {
    ProfileSliceRequest {
        filename: "selection-catalog.3mf",
        catalog_json: catalog,
        selection_json: selection,
        plate,
        overrides,
        placement: Placement::None,
    }
}

async fn assert_catalog_slices_like_full(
    label: &str,
    input: Vec<u8>,
    full_catalog: &PresetCatalogHandle,
    full_json: &str,
    selection: &str,
) {
    let overrides = ConfigOverrides::default();
    let full_session = PlaterSession::load_with_profiles(
        input.clone(),
        GuiProfileSliceRequest(request(full_json, selection, None, &overrides)),
    )
    .await
    .unwrap();
    let small_json = full_session
        .selection_catalog_json(full_catalog, selection)
        .unwrap();
    assert!(
        small_json.len() < 300 * 1024,
        "{label}: small catalog is {} bytes",
        small_json.len()
    );
    let small_session = PlaterSession::load_with_profiles(
        input,
        GuiProfileSliceRequest(request(&small_json, selection, None, &overrides)),
    )
    .await
    .unwrap();
    let plates: Vec<u32> = full_session
        .project()
        .plates()
        .iter()
        .map(|plate| plate.id())
        .collect();
    assert!(!plates.is_empty());
    for plate in plates {
        let full = slice_plater_with_profiles(
            &full_session,
            GuiProfileSliceRequest(request(full_json, selection, Some(plate), &overrides)),
            false,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        let small = slice_plater_with_profiles(
            &small_session,
            GuiProfileSliceRequest(request(&small_json, selection, Some(plate), &overrides)),
            false,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        assert_eq!(
            full.gcode, small.gcode,
            "{label}: plate {plate} G-code differs"
        );
    }
}

#[tokio::test]
async fn six_plate_project_small_catalog_slices_like_full() {
    let full_json = catalog_json(false);
    let full_catalog = PresetCatalogHandle::from_json(&full_json).unwrap();
    let input = fs::read(repo_root().join("web/e2e/fixtures/slicePool/six-plates.3mf")).unwrap();
    assert_catalog_slices_like_full("six-plate", input, &full_catalog, &full_json, FROM_PROJECT)
        .await;
}

#[tokio::test]
async fn h2d_project_small_catalog_slices_like_full() {
    let full_json = catalog_json(false);
    let full_catalog = PresetCatalogHandle::from_json(&full_json).unwrap();
    let input =
        fs::read(repo_root().join("tests/parity/brim-extruder-printable/single-pla-right.3mf"))
            .unwrap();
    assert_catalog_slices_like_full("h2d", input, &full_catalog, &full_json, FROM_PROJECT).await;
}

#[tokio::test]
async fn user_preset_two_filaments_small_catalog_slices_like_full() {
    let full_json = catalog_json(true);
    let full_catalog = PresetCatalogHandle::from_json(&full_json).unwrap();
    let input = fs::read(repo_root().join("tests/parity/ordered-brim-owner/plate2-tower-brim.3mf"))
        .unwrap();
    assert_catalog_slices_like_full(
        "user-preset",
        input,
        &full_catalog,
        &full_json,
        USER_SELECTION,
    )
    .await;
}
