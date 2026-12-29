//! Nullable filament keys after slot edits, witnessed in the 2.5.5 window with and
//! without Creality system presets (`docs/architecture/web-nullable-filament-keys.md`).

use std::path::Path;

use ares_core::{
    ConfigOverrides, FilamentSlotEdit, GenerationMetadata, GuiProfileSliceRequest, LoadStrategy,
    Placement, PlaterSession, ProfileSliceRequest, SlicerContext, slice_plater_with_profiles,
};
use serde_json::{Value, json};

use crate::runner::repo_root;

const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const CREALITY_SELECTION: &str = r#"{"from_project":true,"load_and_select":"always"}"#;
const CREALITY_PETG: &str = r#"{"machine":"Creality Ender-3 0.4 nozzle","process":"0.20mm Standard @Creality Ender3 0.4","filaments":["Generic PLA @Creality","Generic PETG @Creality"]}"#;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Unchanged,
    Add,
    DeleteSlot2,
    Combo,
}

struct Expected {
    nc: &'static [&'static str],
    nc_header: Option<&'static str>,
    flow: &'static str,
}

fn vendor(root: &Path, name: &str) -> Value {
    let index: Value =
        serde_json::from_slice(&std::fs::read(root.join(format!("{name}.json"))).unwrap()).unwrap();
    let files = [
        "machine_model_list",
        "machine_list",
        "process_list",
        "filament_list",
    ]
    .into_iter()
    .flat_map(|kind| index[kind].as_array().into_iter().flatten())
    .map(|entry| {
        let path = entry["sub_path"].as_str().unwrap();
        let value: Value =
            serde_json::from_slice(&std::fs::read(root.join(name).join(path)).unwrap()).unwrap();
        (path.to_owned(), value)
    })
    .collect::<serde_json::Map<_, _>>();
    json!({"id": name, "index": index, "files": files})
}

fn catalog(vendors: &[&str]) -> String {
    let root = repo_root().join("OrcaSlicer/resources/profiles");
    let vendors: Vec<Value> = vendors.iter().map(|name| vendor(&root, name)).collect();
    json!({"vendors": vendors, "imports": []}).to_string()
}

fn session(action: Action, catalog: &str) -> PlaterSession {
    let input = std::fs::read(repo_root().join(PAINTED)).unwrap();
    let filename = Path::new(PAINTED).file_name().unwrap().to_str().unwrap();
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename,
        catalog_json: catalog,
        selection_json: CREALITY_SELECTION,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    };
    let imported = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(ares_core::import_three_mf(
            input,
            LoadStrategy::LOAD_MODEL | LoadStrategy::LOAD_CONFIG,
            request,
        ))
        .unwrap();
    let mut session = PlaterSession::from_import_with_presets(imported, filename, catalog).unwrap();
    match action {
        Action::Add => {
            session.edit_filament_slots(FilamentSlotEdit::Add).unwrap();
        }
        Action::DeleteSlot2 => {
            session
                .edit_filament_slots(FilamentSlotEdit::Delete { slot: 2 })
                .unwrap();
        }
        Action::Unchanged | Action::Combo => {}
    }
    session
}

fn selection(action: Action, creality: bool) -> &'static str {
    if action == Action::Combo && creality {
        CREALITY_PETG
    } else {
        CREALITY_SELECTION
    }
}

fn save(session: &PlaterSession, catalog: &str, selection: &str) -> Value {
    let overrides = ConfigOverrides::default();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "painted-split-beam-on.3mf",
        catalog_json: catalog,
        selection_json: selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    let bytes = session.save_project_with_profiles(request).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("Metadata/project_settings.config").unwrap(),
        &mut text,
    )
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn gcode(session: &PlaterSession, catalog: &str, selection: &str) -> String {
    let overrides = ConfigOverrides::default();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "painted-split-beam-on.3mf",
        catalog_json: catalog,
        selection_json: selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    let gcode = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(slice_plater_with_profiles(
            session,
            request,
            false,
            GenerationMetadata::default(),
            SlicerContext::new(0),
        ))
        .unwrap()
        .gcode;
    String::from_utf8(gcode).unwrap()
}

fn header(gcode: &str, key: &str) -> Option<String> {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
}

#[test]
fn nullable_filament_keys_match_255_window_with_and_without_creality() {
    let plain_catalog = catalog(&["OrcaFilamentLibrary"]);
    let creality_catalog = catalog(&["OrcaFilamentLibrary", "Creality"]);
    let plain = [
        (
            Action::Unchanged,
            Expected {
                nc: &["10", "10"],
                nc_header: Some("10,10"),
                flow: "0.98,0.98",
            },
        ),
        (
            Action::Add,
            Expected {
                nc: &["10", "10", "10"],
                nc_header: Some("10,10,10"),
                flow: "0.98,0.98,0.98",
            },
        ),
        (
            Action::DeleteSlot2,
            Expected {
                nc: &["10"],
                nc_header: Some("10"),
                flow: "0.98",
            },
        ),
        (
            Action::Combo,
            Expected {
                nc: &["10", "10"],
                nc_header: Some("10,10"),
                flow: "0.98,0.98",
            },
        ),
    ];
    // PresetBundle.cpp:508-518: the system filament default leaves nullable override
    // keys nil; a project without Creality installed keeps the FullPrintConfig value 10.
    let creality = [
        (
            Action::Unchanged,
            Expected {
                nc: &["nil", "nil"],
                nc_header: None,
                flow: "0.98,0.98",
            },
        ),
        (
            Action::Add,
            Expected {
                nc: &["nil", "nil", "nil"],
                nc_header: None,
                flow: "0.98,0.98,0.98",
            },
        ),
        (
            Action::DeleteSlot2,
            Expected {
                nc: &["nil"],
                nc_header: None,
                flow: "0.98",
            },
        ),
        (
            Action::Combo,
            Expected {
                nc: &["nil", "nil"],
                nc_header: None,
                flow: "0.98,0.95",
            },
        ),
    ];
    for (creality_installed, (catalog, cases)) in [
        (false, (&plain_catalog, &plain)),
        (true, (&creality_catalog, &creality)),
    ] {
        for (action, expected) in cases {
            let selection = selection(*action, creality_installed);
            let session = session(*action, catalog);
            let saved = save(&session, catalog, selection);
            assert_eq!(
                saved.get("filament_retract_length_nc"),
                Some(&json!(expected.nc)),
                "saved filament_retract_length_nc, Creality={creality_installed}, action={}",
                label(*action)
            );
            assert_eq!(
                saved.get("filament_flow_ratio"),
                Some(&json!(expected.flow.split(',').collect::<Vec<_>>())),
                "saved filament_flow_ratio, Creality={creality_installed}, action={}",
                label(*action)
            );
            let gcode = gcode(&session, catalog, selection);
            assert_eq!(
                header(&gcode, "filament_retract_length_nc").as_deref(),
                expected.nc_header,
                "G-code filament_retract_length_nc header, Creality={creality_installed}, action={}",
                label(*action)
            );
            assert_eq!(
                header(&gcode, "filament_flow_ratio").as_deref(),
                Some(expected.flow),
                "G-code filament_flow_ratio header, Creality={creality_installed}, action={}",
                label(*action)
            );
        }
    }
}

fn label(action: Action) -> &'static str {
    match action {
        Action::Unchanged => "unchanged",
        Action::Add => "add",
        Action::DeleteSlot2 => "delete slot 2",
        Action::Combo => "slot 2 -> Generic PETG @Creality",
    }
}
