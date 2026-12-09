use std::{fs, path::Path};

use serde_json::{Value, json};

use super::{
    Members, OrcaRunner, STL, ares_bin, args, artifacts_dir, compare_members, presets,
    route_controls::second_filament, run_success,
};

const SETTINGS: &str = "Metadata/project_settings.config";
const SAVED: &[u8] =
    include_bytes!("../../../../../../tests/parity/cli-saved-unsliced-overrides/saved.3mf");

enum Input {
    Stl,
    Saved,
}

#[test]
fn cli_unsliced_stl_settings_overlay_explicit_maps() {
    compare_maps(Input::Stl);
}

#[test]
fn cli_unsliced_saved_settings_overlay_explicit_maps() {
    compare_maps(Input::Saved);
}

fn compare_maps(input: Input) {
    compare(
        input,
        false,
        &[
            "--filament-map",
            "1,1",
            "--filament-nozzle-map",
            "1,1",
            "--filament-volume-map",
            "0,0",
        ],
        &[
            ("filament_map", json!(["1"]), json!(["1", "1"])),
            ("filament_nozzle_map", json!(["1"]), json!(["1", "1"])),
            ("filament_volume_map", json!(["0"]), json!(["0", "0"])),
        ],
    );
}

#[test]
fn cli_unsliced_stl_settings_overlay_nozzle_volume_type() {
    compare_nozzle_volume_type(Input::Stl);
}

#[test]
fn cli_unsliced_saved_settings_overlay_nozzle_volume_type() {
    compare_nozzle_volume_type(Input::Saved);
}

fn compare_nozzle_volume_type(input: Input) {
    compare(
        input,
        false,
        &["--nozzle-volume-type", "High Flow"],
        &[(
            "nozzle_volume_type",
            json!(["Standard"]),
            json!(["High Flow"]),
        )],
    );
}

#[test]
fn cli_unsliced_stl_settings_overlay_refresh_file_is_inert() {
    compare(Input::Stl, true, &[], &[]);
}

fn compare(input: Input, refresh: bool, extra: &[&str], changed_fields: &[(&str, Value, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let (filename, bytes, presets) = match input {
        Input::Stl => {
            let (settings, filament) = presets(&root);
            let second = second_filament(&root, &filament);
            let filaments = format!("{filament};{}", second.display());
            ("fresh.stl", STL, Some((settings, filaments)))
        }
        Input::Saved => ("saved.3mf", SAVED, None),
    };
    let model = root.join(filename);
    fs::write(&model, bytes).unwrap();
    let files = presets
        .as_ref()
        .map(|(settings, filaments)| (settings.as_str(), filaments.as_str()));
    let mut options = Vec::new();
    if refresh {
        options.push("--uptodate");
    }
    let control = args(None, Some("0"), files, &options, &[&model]);
    let replacement = root.join("refresh-process.json");
    if refresh {
        let (settings, _) = files.unwrap();
        let loaded_process = settings.split(';').nth(1).unwrap();
        let mut process: Value =
            serde_json::from_slice(&fs::read(loaded_process).unwrap()).unwrap();
        assert_eq!(process["layer_height"], "0.2");
        process["layer_height"] = json!("0.26");
        fs::write(&replacement, serde_json::to_vec_pretty(&process).unwrap()).unwrap();
        options.extend(["--uptodate-settings", replacement.to_str().unwrap()]);
    }
    options.extend_from_slice(extra);
    let explicit = args(None, Some("0"), files, &options, &[&model]);
    let cases = [("control", control), ("explicit", explicit)];
    let native = cases
        .each_ref()
        .map(|(name, argv)| run_success(runner.bin(), &root, &format!("native-{name}"), argv));
    let [
        (before, before_report, before_stdout),
        (after, after_report, after_stdout),
    ] = &native;
    assert_eq!(before_report, after_report, "{root:?}");
    assert_eq!(before_stdout, after_stdout, "{root:?}");
    compare_native_settings(before, after, changed_fields, &root);

    for ((name, argv), (members, report, stdout)) in cases.iter().zip(native) {
        let run = format!("ares-{name}");
        let (actual, actual_report, actual_stdout) = run_success(ares_bin(), &root, &run, argv);
        assert_eq!(report, actual_report, "{root:?}");
        assert_eq!(stdout, actual_stdout, "{root:?}");
        compare_members(&members, &actual, &root.join(run));
    }
}

fn compare_native_settings(
    before: &Members,
    after: &Members,
    fields: &[(&str, Value, Value)],
    root: &Path,
) {
    assert_eq!(before.len(), 9, "{root:?}");
    assert_eq!(after.len(), 9, "{root:?}");
    for ((name, bytes), (actual, changed)) in before.iter().zip(after) {
        assert_eq!(name, actual, "{root:?}");
        if name == SETTINGS {
            let mut base: Value = serde_json::from_slice(bytes).unwrap();
            let mut export: Value = serde_json::from_slice(changed).unwrap();
            assert_eq!(base["layer_height"], "0.2", "{root:?}");
            if fields.is_empty() {
                assert_eq!(bytes, changed, "{name} {root:?}");
            }
            for (field, omitted, explicit) in fields {
                assert_eq!(
                    base.as_object_mut().unwrap().remove(*field).as_ref(),
                    Some(omitted)
                );
                assert_eq!(
                    export.as_object_mut().unwrap().remove(*field).as_ref(),
                    Some(explicit)
                );
            }
            assert_eq!(base, export, "{name} {root:?}");
        } else {
            assert_eq!(bytes, changed, "{name} {root:?}");
        }
    }
}
