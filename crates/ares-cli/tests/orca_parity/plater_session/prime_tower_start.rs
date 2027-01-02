//! Where the prime tower stands in a new project and after a printer choice
//! (`PartPlateList::set_default_wipe_tower_pos_for_plate`, `PartPlate.cpp:6372-6463`, 2.5.5),
//! against projects the original's window saved: `cube10.stl` on the X1C, the printer chosen in
//! the list, then a second filament added and a copy of the cube printed with it.

use ares_core::{ConfigOverrides, Placement, PlaterSession, ProfileSliceRequest};
use serde_json::{Value, json};

use super::super::super::plater_archive::read_entry;
use super::super::super::vendor;
use crate::runner::repo_root;

const PROFILES: &str = "OrcaSlicer/resources/profiles";

fn settings(project: &[u8]) -> Value {
    serde_json::from_str(&read_entry(project, "Metadata/project_settings.config")).unwrap()
}

/// The settings of the project the original's window saved.
fn saved(name: &str) -> Value {
    let path = format!("tests/parity/prime-tower-start/{name}.3mf");
    settings(&std::fs::read(repo_root().join(path)).unwrap())
}

/// `run` with the presets of `saved` and its first filament, the only one when the printer was
/// chosen.
fn with_presets<T>(
    catalog: &str,
    saved: &Value,
    run: impl FnOnce(ProfileSliceRequest<'_>) -> T,
) -> T {
    let selection = json!({
        "machine": saved["printer_settings_id"],
        "process": saved["print_settings_id"],
        "filaments": [saved["filament_settings_id"][0]],
    })
    .to_string();
    run(ProfileSliceRequest {
        filename: "cube10.stl",
        catalog_json: catalog,
        selection_json: &selection,
        plate: None,
        overrides: &ConfigOverrides::default(),
        placement: Placement::None,
    })
}

fn tower(name: &str, settings: &Value) -> String {
    format!(
        "{name}: {} {}",
        settings["wipe_tower_x"], settings["wipe_tower_y"]
    )
}

#[test]
fn prime_tower_starts_and_restarts_where_the_window_puts_it() {
    let vendors = ["OrcaFilamentLibrary", "BBL", "Creality", "FLSun", "LH"]
        .map(|name| vendor(&repo_root().join(PROFILES), name));
    let catalog = json!({"vendors": vendors, "imports": []}).to_string();
    let cube = std::fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let opened = |session: &PlaterSession| {
        settings(&session.save_project(&ConfigOverrides::default()).unwrap())
    };

    let window = saved("new-project");
    let mut session = with_presets(&catalog, &window, |request| {
        PlaterSession::load_model_file_with_profiles(&cube, "cube10.stl", request)
    })
    .unwrap();
    let mut ours = vec![tower("new-project", &opened(&session))];
    let mut native = vec![tower("new-project", &window)];
    // The P1S has the X1C's bed: the choice alone puts the tower back.
    for printer in [
        "p1s",
        "a1",
        "a2l",
        "h2d",
        "ender3",
        "lh-stinger",
        "q5",
        "x1c",
    ] {
        session.move_prime_tower(0, [[0.0, 0.0], [20.0, 20.0]], [50.0, 50.0]);
        let window = saved(printer);
        with_presets(&catalog, &window, |request| {
            session.apply_config_change(request)
        })
        .unwrap();
        ours.push(tower(printer, &opened(&session)));
        native.push(tower(printer, &window));
    }
    assert_eq!(ours, native);
}

/// The original asks the vendor model's id for "N9" (`PartPlate.cpp:6390-6394`), the session
/// knows the model's name.
#[test]
fn the_a2l_is_the_only_n9() {
    let profiles = repo_root().join(PROFILES);
    let read = |path: std::path::PathBuf| -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    };
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&profiles).unwrap() {
        let index = entry.unwrap().path();
        if index
            .extension()
            .is_none_or(|extension| extension != "json")
        {
            continue;
        }
        let vendor = index.with_extension("");
        for model in read(index)["machine_model_list"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let model = read(vendor.join(model["sub_path"].as_str().unwrap()));
            if model["model_id"] == "N9" {
                names.push(model["name"].clone());
            }
        }
    }
    assert_eq!(names, ["Bambu Lab A2L"]);
}

/// New Project with the LH Stinger preset and `cube10.stl` places the tower on the empty plate.
#[test]
fn lh_stinger_new_project_uses_the_empty_plate_place() {
    let vendors = ["OrcaFilamentLibrary", "BBL", "Creality", "FLSun", "LH"]
        .map(|name| vendor(&repo_root().join(PROFILES), name));
    let catalog = json!({"vendors": vendors, "imports": []}).to_string();
    let cube = std::fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let window = saved("lh-stinger-new");
    let session = with_presets(&catalog, &window, |request| {
        PlaterSession::load_model_file_with_profiles(&cube, "cube10.stl", request)
    })
    .unwrap();
    let settings = settings(&session.save_project(&ConfigOverrides::default()).unwrap());
    assert_eq!(
        tower("lh-stinger-new", &settings),
        tower("lh-stinger-new", &window)
    );
}
