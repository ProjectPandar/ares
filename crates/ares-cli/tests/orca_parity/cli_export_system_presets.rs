#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, os::unix::fs::symlink, path::Path};

use serde_json::{Value, json};

use super::{
    cli_compatible_expression_group::stage_installed_cli,
    cli_no_check::{inventory, run},
    export_3mf::archive_members,
    export_3mf_sliced_rejection::rewrite_project,
};
use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

const PROCESS: &str = "0.20mm Standard @BBL X1C";

#[derive(Clone, Copy)]
enum Bundle {
    Modified,
    ExplicitMachine,
    Dirty(&'static str),
    ProcessOnly,
    Missing,
    OtherVendor,
    Broken,
    BrokenLibrary,
    CacheOnly,
    ResourceDecoy,
}

#[derive(Clone, Copy)]
enum Action {
    Settings,
    Stdout,
    Project,
    SlicedProject,
}

#[test]
fn refresh_uses_data_process_for_settings() {
    compare(Bundle::Modified, Action::Settings, true);
}

#[test]
fn refresh_uses_data_process_for_project() {
    compare(Bundle::Modified, Action::Project, true);
}

#[test]
fn refresh_uses_data_process_for_sliced_project() {
    compare(Bundle::Modified, Action::SlicedProject, true);
}

#[test]
fn explicit_refresh_machine_supplies_the_settings_report() {
    compare(Bundle::ExplicitMachine, Action::Settings, true);
}

#[test]
fn explicit_refresh_machine_supplies_the_project_report() {
    compare(Bundle::ExplicitMachine, Action::Project, true);
}

#[test]
fn dirty_layer_height_allows_the_system_wall_count() {
    compare(Bundle::Dirty("layer_height"), Action::Settings, false);
}

#[test]
fn dirty_wall_count_keeps_the_project_value() {
    compare(Bundle::Dirty("wall_loops"), Action::Settings, false);
}

#[test]
fn keep_embedded_settings_without_refresh() {
    compare(Bundle::Modified, Action::Settings, false);
}

#[test]
fn keep_embedded_project_without_refresh() {
    compare(Bundle::Modified, Action::Project, false);
}

#[test]
fn missing_vendor_uses_installed_settings() {
    compare(Bundle::Missing, Action::Settings, true);
}

#[test]
fn missing_vendor_uses_installed_project() {
    compare(Bundle::Missing, Action::Project, false);
}

#[test]
fn other_installed_vendor_cannot_claim_the_process() {
    compare(Bundle::OtherVendor, Action::Project, true);
}

#[test]
fn missing_filament_in_selected_vendor_keeps_embedded_slot() {
    compare(Bundle::ProcessOnly, Action::Stdout, true);
}

#[test]
fn missing_filament_does_not_fall_back_in_project() {
    compare(Bundle::ProcessOnly, Action::Project, true);
}

#[test]
fn invalid_selected_vendor_keeps_embedded_settings() {
    compare(Bundle::Broken, Action::Settings, true);
}

#[test]
fn invalid_local_library_prevents_vendor_load() {
    compare(Bundle::BrokenLibrary, Action::Project, true);
}

#[test]
fn invalid_local_cache_still_selects_the_data_root() {
    compare(Bundle::CacheOnly, Action::Settings, true);
}

#[test]
fn machine_full_stays_installation_relative() {
    compare(Bundle::ResourceDecoy, Action::Settings, false);
}

fn stage(data: &Path, bundle: Bundle) {
    let system = data.join("system");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    if matches!(bundle, Bundle::Missing) {
        return;
    }
    fs::create_dir_all(&system).unwrap();
    match bundle {
        Bundle::ResourceDecoy => {
            for base in [
                data.join("profiles"),
                data.join("resources/profiles"),
                system,
            ] {
                let full = base.join("BBL/machine_full");
                fs::create_dir_all(&full).unwrap();
                fs::write(full.join("Bambu Lab X1 Carbon 0.4 nozzle.json"), b"invalid").unwrap();
            }
            return;
        }
        Bundle::Broken | Bundle::CacheOnly => {
            let name = if matches!(bundle, Bundle::Broken) {
                "BBL.json"
            } else {
                "BBL.opc"
            };
            fs::write(system.join(name), b"invalid").unwrap();
            return;
        }
        Bundle::BrokenLibrary => {
            fs::write(system.join("OrcaFilamentLibrary.json"), b"invalid").unwrap()
        }
        _ => {}
    }
    let vendor = if matches!(bundle, Bundle::OtherVendor) {
        "Prusa"
    } else {
        "BBL"
    };
    let target = system.join(vendor);
    fs::create_dir_all(target.join("process")).unwrap();
    let path = format!("process/{PROCESS}.json");
    let mut process: Value =
        serde_json::from_slice(&fs::read(profiles.join("BBL").join(&path)).unwrap()).unwrap();
    process["wall_loops"] = "4".into();
    let mut index: Value =
        serde_json::from_slice(&fs::read(profiles.join("BBL.json")).unwrap()).unwrap();
    if matches!(
        bundle,
        Bundle::Modified | Bundle::ExplicitMachine | Bundle::Dirty(_)
    ) {
        for dir in [
            "BBL/filament",
            "BBL/machine",
            "OrcaFilamentLibrary",
            "OrcaFilamentLibrary.json",
        ] {
            symlink(profiles.join(dir), system.join(dir)).unwrap();
        }
        for item in index["process_list"].as_array().unwrap() {
            let other = item["sub_path"].as_str().unwrap();
            if other != path {
                symlink(profiles.join("BBL").join(other), target.join(other)).unwrap();
            }
        }
    } else {
        for key in ["machine_model_list", "machine_list", "filament_list"] {
            index[key] = json!([]);
        }
        index["process_list"]
            .as_array_mut()
            .unwrap()
            .retain(|row| row["name"] == PROCESS);
        process.as_object_mut().unwrap().remove("inherits");
    }
    fs::write(target.join(path), process.to_string()).unwrap();
    fs::write(system.join(format!("{vendor}.json")), index.to_string()).unwrap();
}

fn compare(bundle: Bundle, action: Action, refresh: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("export-system-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let data = root.join("data");
    stage(&data, bundle);
    let mut args: Vec<OsString> = ["--debug", "0"].map(Into::into).into();
    if refresh {
        args.push("--uptodate".into());
    }
    let mut input = repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
    if let Bundle::Dirty(key) = bundle {
        let project = rewrite_project(&fs::read(&input).unwrap(), |name, text| {
            if name != "Metadata/project_settings.config" {
                return text.to_owned();
            }
            let mut config: Value = serde_json::from_str(text).unwrap();
            config["different_settings_to_system"] = json!([key, "", ""]);
            config.to_string()
        });
        input = root.join("dirty.3mf");
        fs::write(&input, project).unwrap();
    }
    if matches!(bundle, Bundle::ExplicitMachine) {
        let (_, bytes) = archive_members(&input)
            .into_iter()
            .find(|(name, _)| name == "Metadata/project_settings.config")
            .unwrap();
        let saved: Value = serde_json::from_slice(&bytes).unwrap();
        let mut machine = json!({
            "type": "machine", "from": "system", "name": saved["printer_settings_id"],
            "upward_compatible_machine": [saved["upward_compatible_machine"][0], saved["upward_compatible_machine"][1]],
        });
        for key in [
            "printer_model",
            "printable_area",
            "printable_height",
            "machine_start_gcode",
            "machine_end_gcode",
            "machine_pause_gcode",
            "change_filament_gcode",
            "layer_change_gcode",
            "time_lapse_gcode",
        ] {
            machine[key] = saved[key].clone();
        }
        let path = root.join("machine.json");
        fs::write(&path, machine.to_string()).unwrap();
        args.extend(["--uptodate-settings".into(), path.into_os_string()]);
    }
    let flags: &[&str] = match action {
        Action::Settings => &["--export-settings", "out/settings.json"],
        Action::Stdout => &["--export-settings", "-"],
        Action::Project => &["--export-3mf", "out/model.3mf"],
        Action::SlicedProject => &["--export-3mf", "out/model.3mf", "--slice", "0"],
    };
    args.extend(flags.iter().map(OsString::from));
    args.push("--datadir".into());
    args.push(data.clone().into());
    args.push(input.into_os_string());
    fs::write(root.join("argv"), format!("{args:?}\n")).unwrap();
    let observe = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &args);
        let cwd = root.join(engine).join("cwd");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{cwd:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty(), "{cwd:?}");
        assert!(data.is_dir());
        let report = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        let bytes = match action {
            Action::Stdout => output.stdout.clone(),
            Action::Settings => fs::read(cwd.join("out/settings.json")).unwrap(),
            _ => {
                archive_members(&cwd.join("out/model.3mf"))
                    .into_iter()
                    .find(|(name, _)| name == "Metadata/project_settings.config")
                    .unwrap()
                    .1
            }
        };
        let settings: Value = serde_json::from_slice(&bytes).unwrap();
        let walls = if (refresh
            && matches!(
                bundle,
                Bundle::Modified | Bundle::ProcessOnly | Bundle::ExplicitMachine
            ))
            || matches!(bundle, Bundle::Dirty("layer_height"))
        {
            "4"
        } else {
            "2"
        };
        assert_eq!(settings["wall_loops"], walls, "{cwd:?}");
        let flow = match bundle {
            Bundle::ProcessOnly | Bundle::Broken | Bundle::BrokenLibrary | Bundle::CacheOnly => {
                json!(["0.98"])
            }
            _ => json!(["0.98", "0.98"]),
        };
        assert_eq!(settings["filament_flow_ratio"], flow, "{cwd:?}");
        let keys = [
            "printer_settings_id",
            "print_settings_id",
            "filament_settings_id",
            "filament_ids",
            "inherits_group",
            "different_settings_to_system",
            "layer_height",
            "wall_loops",
            "filament_flow_ratio",
        ];
        let values = keys.map(|key| settings[key].clone());
        if matches!(bundle, Bundle::Missing) {
            fs::remove_dir(&data).unwrap();
        }
        (inventory(&cwd), report, output.stdout, values)
    };
    let native = observe(runner.bin(), "native");
    let ares = observe(&stage_installed_cli(&root), "ares");
    assert_eq!(ares, native, "{root:?}");
}
