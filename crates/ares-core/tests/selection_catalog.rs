//! A selection catalog carries the selected printer, process and filament
//! documents with their parent chains and compatibility documents, and slices
//! every plate byte-for-byte like the full catalog.

use std::fs;
use std::path::{Path, PathBuf};

use ares_core::{
    ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, LoadStrategy, Placement,
    PlaterSession, PresetCatalogHandle, ProfileSliceRequest, SlicerContext, import_three_mf,
    slice_plater_with_profiles,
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
    let input = fs::read(repo_root().join("web/e2e/fixtures/sliceAll/small-plates.3mf")).unwrap();
    let mut input_bytes = Vec::new();
    {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&input)).unwrap();
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut input_bytes));
        let options = zip::write::SimpleFileOptions::default();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let text = String::from_utf8(data).unwrap();
                let text = text
                    .replace(
                        "\"Bambu PLA Basic @BBL X1C\"",
                        "\"Bambu PLA Basic @BBL X1C(handover.3mf)\"",
                    )
                    .replace(
                        "\"0.20mm Standard @BBL X1C\"",
                        "\"0.20mm Standard @BBL X1C(handover.3mf)\"",
                    )
                    .replace(
                        "\"Bambu Lab X1 Carbon 0.4 nozzle\"",
                        "\"Bambu Lab X1 Carbon 0.4 nozzle(handover.3mf)\"",
                    );
                data = text.into_bytes();
            }
            writer.start_file(name, options).unwrap();
            std::io::Write::write_all(&mut writer, &data).unwrap();
        }
        writer.finish().unwrap();
    }
    let input = input_bytes;
    assert_catalog_slices_like_full(
        "user-preset",
        input,
        &full_catalog,
        &full_json,
        USER_SELECTION,
    )
    .await;
}

fn handover_request<'a>(
    catalog: &'a str,
    selection: &'a str,
    plate: Option<u32>,
    overrides: &'a ConfigOverrides,
) -> GuiProfileSliceRequest<'a> {
    GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "handover.3mf",
        catalog_json: catalog,
        selection_json: selection,
        plate,
        overrides,
        placement: Placement::None,
    })
}

#[tokio::test]
async fn handed_over_session_keeps_the_session_preset_names() {
    let mut catalog: serde_json::Value = serde_json::from_str(&catalog_json(false)).unwrap();
    let mut imports = Vec::new();
    for vendor in catalog["vendors"].as_array_mut().unwrap() {
        for file in vendor["files"].as_object_mut().unwrap().values_mut() {
            let Some(name) = file["name"].as_str().map(str::to_owned) else {
                continue;
            };
            let identity = match file["type"].as_str() {
                Some("machine") => "printer_settings_id",
                Some("process") => "print_settings_id",
                Some("filament") => "filament_settings_id",
                _ => continue,
            };
            if !matches!(
                name.as_str(),
                "Bambu Lab X1 Carbon 0.4 nozzle"
                    | "0.20mm Standard @BBL X1C"
                    | "Bambu PLA Basic @BBL X1C"
            ) {
                continue;
            }
            if name == "0.20mm Standard @BBL X1C" {
                file["layer_height"] = serde_json::json!("0.21");
            }
            let mut renamed = file.clone();
            let new_name = format!("{name}(handover.3mf)");
            renamed["name"] = serde_json::json!(new_name);
            renamed[identity] = serde_json::json!(new_name);
            if let Some(object) = renamed.as_object_mut() {
                object.remove("inherits");
            }
            imports.push(renamed);
        }
    }
    catalog["imports"] = serde_json::json!([{"profiles": imports}]);
    let catalog = catalog.to_string();
    let input = fs::read(repo_root().join("web/e2e/fixtures/sliceAll/small-plates.3mf")).unwrap();
    let mut input_bytes = Vec::new();
    {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&input)).unwrap();
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut input_bytes));
        let options = zip::write::SimpleFileOptions::default();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                let text = String::from_utf8(data).unwrap();
                let text = text
                    .replace(
                        "\"Bambu PLA Basic @BBL X1C\"",
                        "\"Bambu PLA Basic @BBL X1C(handover.3mf)\"",
                    )
                    .replace(
                        "\"0.20mm Standard @BBL X1C\"",
                        "\"0.20mm Standard @BBL X1C(handover.3mf)\"",
                    )
                    .replace(
                        "\"Bambu Lab X1 Carbon 0.4 nozzle\"",
                        "\"Bambu Lab X1 Carbon 0.4 nozzle(handover.3mf)\"",
                    );
                data = text.into_bytes();
            }
            writer.start_file(name, options).unwrap();
            std::io::Write::write_all(&mut writer, &data).unwrap();
        }
        writer.finish().unwrap();
    }
    let input = input_bytes;
    let overrides = ConfigOverrides::default();
    let explicit = r#"{"machine":"Bambu Lab X1 Carbon 0.4 nozzle(handover.3mf)","process":"0.20mm Standard @BBL X1C(handover.3mf)","filaments":["Bambu PLA Basic @BBL X1C(handover.3mf)","Bambu PLA Basic @BBL X1C(handover.3mf)","Bambu PLA Basic @BBL X1C(handover.3mf)"]}"#;
    let imported = import_three_mf(
        &input,
        LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG | LoadStrategy::ADD_DEFAULT_INSTANCES,
        ProfileSliceRequest {
            filename: "handover.3mf",
            catalog_json: &catalog,
            selection_json: explicit,
            plate: None,
            overrides: &overrides,
            placement: Placement::None,
        },
    )
    .await
    .unwrap();
    let main = PlaterSession::from_import_with_presets(imported, "handover.3mf", &catalog).unwrap();
    let main_slice = slice_plater_with_profiles(
        &main,
        handover_request(&catalog, FROM_PROJECT, Some(1), &overrides),
        false,
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let saved = main
        .save_project_with_profiles(handover_request(&catalog, FROM_PROJECT, None, &overrides))
        .unwrap();
    let helper = PlaterSession::load_with_profiles(
        saved,
        handover_request(&catalog, FROM_PROJECT, None, &overrides),
    )
    .await
    .unwrap();
    let helper_slice = slice_plater_with_profiles(
        &helper,
        handover_request(&catalog, FROM_PROJECT, Some(1), &overrides),
        false,
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let ids = |gcode: &[u8]| {
        String::from_utf8_lossy(gcode)
            .lines()
            .filter(|line| {
                line.starts_with("; print_settings_id =")
                    || line.starts_with("; filament_settings_id =")
                    || line.starts_with("; printer_settings_id =")
            })
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&main_slice.gcode), ids(&helper_slice.gcode));
}
