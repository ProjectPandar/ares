use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::OrcaRunner;

const FIXTURE: &str = "tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf";
/// The fixture is a Bambu project, so the observer needs that vendor's profiles installed.
const VENDOR: &str = "BBL";

fn artifacts(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

/// One semicolon-separated config-block list, the spelling upstream uses for string vectors.
fn config_strings(gcode: &str, key: &str) -> Vec<String> {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("the sliced plate must carry {key}"))
        .trim_start_matches(&prefix)
        .split(';')
        .map(|value| value.trim_matches('"').to_owned())
        .collect()
}

/// Numeric config-block vectors are comma-separated.
fn config_numbers(gcode: &str, key: &str) -> Vec<f64> {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("the sliced plate must carry {key}"))
        .trim_start_matches(&prefix)
        .split(',')
        .map(|value| value.trim().parse().unwrap())
        .collect()
}

fn config_ints(gcode: &str, key: &str) -> Vec<i64> {
    config_numbers(gcode, key)
        .into_iter()
        .map(|value| value as i64)
        .collect()
}

/// A Hub printer document: two units across both toolheads, an external spool, a multi-colour
/// tray, a lowercase colour, a non-opaque colour and an absent slot.
fn hub_printer(ids: &[String], types: &[String]) -> Value {
    let tray = |slot: usize, id: &str, kind: &str, colour: &str, multi: Value, exists: bool| {
        json!({
            "tray_id": slot.to_string(), "type": kind, "color": colour, "multi_color": multi,
            "filament_id": id, "setting_id": Value::Null, "name": format!("tray {slot}"),
            "exists": exists, "toolhead": Value::Null, "global_tray_id": Value::Null,
        })
    };
    json!({
        "id": "printer-under-test", "name": "device under test", "status": "online",
        "materials": {
            "observed_at": "2026-12-08T00:00:00Z", "filament_switch_installed": false,
            "active_tray": {"kind": "ams", "ams_id": "0", "tray_id": "1"},
            "ams_units": [
                {"unit_id": "0", "toolhead": "R", "trays": [
                    tray(0, "", "", "", json!([]), false),
                    tray(1, &ids[1], &types[1], "3060fe", json!(["3060fe", "30bd60"]), true),
                ]},
                {"unit_id": "1", "toolhead": "L", "trays": [
                    tray(0, &ids[2], &types[2], "30BD6080", json!([]), true),
                ]},
            ],
            "external_spools": [
                {"external_id": "255", "tray_id": "0", "type": types[0], "color": "ff6020ff",
                 "multi_color": [], "filament_id": ids[0], "exists": true, "toolhead": "R"},
            ],
        },
    })
}

const COLOURS: [&str; 4] = ["ff6020ff", "3060fe", "30BD6080", "30bd60"];

// Plater.cpp:6110-6165: the fixture supplies tray metadata to the Native sync probe.
// Tags distinguish trays in its report; the fixture has no support filaments.
fn native_trays(hub: &Value, witness: &Value) -> Value {
    let colour = |raw: &Value| {
        let raw = raw.as_str().unwrap();
        if raw.is_empty() {
            Value::String(String::new())
        } else {
            witness[COLOURS.iter().position(|&item| item == raw).unwrap()].clone()
        }
    };
    let entry = |key: i32, id: i32, slot: i32, name: &str, tray: &Value| {
        let multi: Vec<_> = tray["multi_color"]
            .as_array()
            .unwrap()
            .iter()
            .map(colour)
            .collect();
        (
            key.to_string(),
            json!({
                "filament_id": tray["filament_id"], "tag_uid": key.to_string(),
                "ams_id": id.to_string(), "slot_id": slot.to_string(),
                "filament_type": tray["type"], "tray_name": name,
                "filament_colour": colour(&tray["color"]), "filament_colour_type": "0",
                "filament_multi_colour": multi, "filament_exist": tray["exists"],
                "filament_slot_placeholder": false, "filament_is_support": false,
            }),
        )
    };
    let materials = &hub["materials"];
    let mut trays = serde_json::Map::new();
    for unit in materials["ams_units"].as_array().unwrap() {
        let id: i32 = unit["unit_id"].as_str().unwrap().parse().unwrap();
        let head = if unit["toolhead"] == "R" { 0x10000 } else { 0 };
        for tray in unit["trays"].as_array().unwrap() {
            let slot: i32 = tray["tray_id"].as_str().unwrap().parse().unwrap();
            let name = format!("{}{}", char::from(b'A' + id as u8), slot + 1);
            let (key, tray) = entry(head + id * 4 + slot, id, slot, &name, tray);
            trays.insert(key, tray);
        }
    }
    let spool = &materials["external_spools"][0];
    let external: i32 = spool["external_id"].as_str().unwrap().parse().unwrap();
    let (key, tray) = entry(0x10000 + external, external, 0, "Ext", spool);
    trays.insert(key, tray);
    Value::Object(trays)
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The observer loads presets from a data directory, the shape the existing cases prepare in
/// project_preset_selection/support.rs:192-237, with this vendor's real profiles installed so the
/// presets it selects are the ones the project names.
fn observer_root(artifacts: &Path) -> Option<PathBuf> {
    let resources = super::repo_root().join("OrcaSlicer/resources");
    let root = artifacts.join("observer");
    let system = root.join("data/system");
    std::fs::create_dir_all(root.join("data/user/default")).unwrap();
    std::fs::create_dir_all(&system).unwrap();
    let profiles = resources.join("profiles");
    std::fs::copy(
        profiles.join(format!("{VENDOR}.json")),
        system.join(format!("{VENDOR}.json")),
    )
    .unwrap();
    copy_tree(&profiles.join(VENDOR), &system.join(VENDOR));
    Some(root)
}

/// Runs the observer that drives the real `PresetBundle::sync_ams_list`
/// (tools/chain-probe/preset-select-ams.hpp:192) and returns its AMS answer.
fn observe(root: &Path, request: &Value) -> Value {
    let binary = crate::native_environment::value("ARES_ORCA_PRESET_SELECT_BIN").unwrap();
    let _ = std::fs::remove_file(root.join("native.json"));
    std::fs::write(root.join("request.json"), request.to_string()).unwrap();
    let output = std::process::Command::new(&binary)
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("ARES_PRESET_SELECT_REQUEST", root.join("request.json"))
        .output()
        .unwrap();
    std::fs::write(root.join("observer.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "the observer must run the AMS action: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let emitted: Value =
        serde_json::from_slice(&std::fs::read(root.join("native.json")).unwrap()).unwrap();
    emitted["ams_sync"].clone()
}

/// The project state the observer starts from: every vector the plate carries comes from the
/// plate, and the two it never carries come from the project the pinned build loads, repeated per
/// slot because all of this project's slots name one filament preset.
fn project_state(plain: &str, installed: &[String], loaded: &Value) -> Value {
    let per_slot = |key: &str| {
        let value = loaded[key][0].as_str().unwrap_or_default().to_owned();
        vec![value; installed.len()]
    };
    json!({
        "filaments": installed,
        "filament_colour": config_strings(plain, "filament_colour"),
        "filament_multi_colour": per_slot("filament_multi_colour"),
        "filament_colour_type": per_slot("filament_colour_type"),
        "filament_map": config_ints(plain, "filament_map"),
        "filament_nozzle_map": config_ints(plain, "filament_nozzle_map"),
        "filament_volume_map": config_ints(plain, "filament_volume_map"),
        "flush_multiplier": config_numbers(plain, "flush_multiplier"),
        "flush_volumes_vector": config_numbers(plain, "flush_volumes_vector"),
        "flush_volumes_matrix": config_numbers(plain, "flush_volumes_matrix"),
        "support_filament": config_ints(plain, "support_filament")[0],
        "support_interface_filament": config_ints(plain, "support_interface_filament")[0],
    })
}

fn request(root: &Path, plain: &str, installed: &[String], state: Value, trays: Value) -> Value {
    json!({
        "data_directory": root.join("data"),
        "output": root.join("native.json"),
        "ams_sync": {
            "printer": config_strings(plain, "printer_settings_id")[0],
            "process": config_strings(plain, "print_settings_id")[0],
            "installed_filaments": installed,
            "state": state,
            "trays": trays,
            "mode": {"kind": "overwrite"},
            "colour_witness": COLOURS,
        },
    })
}

/// Slices with our binary, returning the process result and the plate it wrote.
fn ares_slice(project: &Path, into: &Path, flags: &[&str]) -> (std::process::Output, PathBuf) {
    std::fs::create_dir_all(into).unwrap();
    let plate = into.join("plate_1.gcode");
    let output = super::application::cli_command()
        .arg("slice")
        .args(flags)
        .args(["--plate", "1", "-o"])
        .arg(&plate)
        .arg(project)
        .output()
        .unwrap();
    (output, plate)
}

#[test]
fn a_hub_printer_file_syncs_the_filament_list_like_the_reference() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let artifacts = artifacts("hub-ams-sync-");
    let project = artifacts.join("input.3mf");
    std::fs::copy(super::repo_root().join(FIXTURE), &project).unwrap();

    let (plain, plate) = ares_slice(&project, &artifacts.join("plain"), &[]);
    assert_eq!(
        plain.status.code(),
        Some(0),
        "the fixture must slice unchanged: {}; {artifacts:?}",
        String::from_utf8_lossy(&plain.stderr)
    );
    let plain = std::fs::read_to_string(&plate).unwrap();
    let ids = config_strings(&plain, "filament_ids");
    let types = config_strings(&plain, "filament_type");
    let installed = config_strings(&plain, "filament_settings_id");
    let document = artifacts.join("hub-printer.json");
    let hub = hub_printer(&ids, &types);
    std::fs::write(&document, hub.to_string()).unwrap();

    let Some(root) = observer_root(&artifacts) else {
        return;
    };
    // The observer reports the project as loaded before any state is seeded, so a first pass with
    // a state built from the plate alone already yields the two vectors no plate carries.
    let seed = project_state(&plain, &installed, &json!({}));
    let discovery = observe(&root, &request(&root, &plain, &installed, seed, json!({})));
    let state = project_state(&plain, &installed, &discovery["loaded_state"]);
    let trays = native_trays(&hub, &discovery["colour_witness"]);
    let native = observe(
        &root,
        &request(&root, &plain, &installed, state.clone(), trays),
    );
    assert_eq!(native["sync_count"], installed.len(), "{artifacts:?}");
    assert_ne!(
        native["state"]["filament_colour"], state["filament_colour"],
        "{artifacts:?}"
    );

    let mut reference = vec!["--slice".to_owned(), "1".to_owned()];
    for key in [
        "filament_colour",
        "filament_multi_colour",
        "filament_colour_type",
    ] {
        let Some(values) = native["state"][key].as_array() else {
            continue;
        };
        reference.push(format!("--{}", key.replace('_', "-")));
        reference.push(
            values
                .iter()
                .map(|value| value.as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
                .join(";"),
        );
    }
    let native_output = artifacts.join("native");
    std::fs::create_dir_all(&native_output).unwrap();
    reference.extend([
        "--outputdir".to_owned(),
        native_output.to_str().unwrap().to_owned(),
        project.to_str().unwrap().to_owned(),
    ]);
    super::stages::run(
        runner.bin(),
        reference,
        super::stages::Stage::Slice,
        &artifacts,
    )
    .unwrap();

    let native_plate = std::fs::read(native_output.join("plate_1.gcode")).unwrap();
    let native_filaments = config_strings(
        std::str::from_utf8(&native_plate).unwrap(),
        "filament_settings_id",
    );
    assert_eq!(
        json!(native_filaments),
        native["state"]["filaments"],
        "{artifacts:?}"
    );

    let (ours, plate) = ares_slice(
        &project,
        &artifacts.join("ares"),
        &["--load-hub-ams", document.to_str().unwrap()],
    );
    std::fs::write(artifacts.join("ares.stderr"), &ours.stderr).unwrap();
    assert_eq!(
        ours.status.code(),
        Some(0),
        "refused a Hub document the reference syncs: {}; {artifacts:?}",
        String::from_utf8_lossy(&ours.stderr)
    );
    let ours = std::fs::read(&plate).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(&native_plate, &ours)
        .unwrap_or_else(|error| panic!("complete synced plate differs; {artifacts:?}: {error}"));
}

#[test]
fn a_hub_printer_file_is_refused_for_a_model_input() {
    let artifacts = artifacts("hub-ams-model-");
    let document = artifacts.join("hub-printer.json");
    let ids = ["id".to_owned(), "id".to_owned(), "id".to_owned()];
    let types = ["PLA".to_owned(), "PLA".to_owned(), "PLA".to_owned()];
    std::fs::write(&document, hub_printer(&ids, &types).to_string()).unwrap();
    let model = super::repo_root().join("tests/parity/arachne/hole.stl");
    let (output, _) = ares_slice(
        &model,
        &artifacts.join("refused"),
        &["--load-hub-ams", document.to_str().unwrap()],
    );
    assert_eq!(
        output.status.code(),
        Some(if cfg!(unix) { 254 } else { -2 }),
        "a model input with the flag must be refused, not synced: {}; {artifacts:?}",
        String::from_utf8_lossy(&output.stderr)
    );
}
