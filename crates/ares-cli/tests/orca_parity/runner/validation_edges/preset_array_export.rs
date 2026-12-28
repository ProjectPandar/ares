use std::{collections::BTreeMap, ffi::OsString, fs, path::Path, process::Command};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{STL_DIR, run_both, work_root};

fn preset_cases() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        (
            "machine-big-traffic",
            "machine",
            json!({
                "default_nozzle_volume_type": ["Big Traffic"],
                "extruder_type": ["DirectDrive"]
            }),
        ),
        (
            "machine-area-joined",
            "machine",
            json!({"printable_area": ["0x0,200x0,200x200,0x200"]}),
        ),
        (
            "machine-area-items",
            "machine",
            json!({"printable_area": ["0x0,200x0", "200x200", "0x200"]}),
        ),
        (
            "machine-retraction-speed",
            "machine",
            json!({"retraction_speed": ["30,30"]}),
        ),
        (
            "machine-host-type",
            "machine",
            json!({"host_type": ["octoprint"]}),
        ),
        (
            "machine-thumbnails",
            "machine",
            json!({"thumbnails": ["16x16/PNG", "300x300/PNG"]}),
        ),
        (
            "process-wall-filament",
            "process",
            json!({"wall_filament": ["1"]}),
        ),
        (
            "process-sparse-filament",
            "process",
            json!({"sparse_infill_filament": ["1"]}),
        ),
        (
            "process-enable-wipe-tower",
            "process",
            json!({"enable_wipe_tower": ["1"]}),
        ),
        (
            "process-support-type",
            "process",
            json!({"support_type": ["hybrid(auto)"]}),
        ),
        (
            "process-wall-infill-order-array",
            "process",
            json!({"wall_infill_order": ["infill/outer wall/inner wall"]}),
        ),
        (
            "process-wall-infill-order-scalar",
            "process",
            json!({"wall_infill_order": "infill/outer wall/inner wall"}),
        ),
        (
            "process-support-angle",
            "process",
            json!({"support_material_angle": ["15"]}),
        ),
        (
            "process-ensure-vertical",
            "process",
            json!({"ensure_vertical_shell_thickness": ["1"]}),
        ),
        ("process-empty-array", "process", json!({"wall_loops": []})),
        (
            "process-counterbore",
            "process",
            json!({"counterbole_hole_bridging": ["sacrificiallayer"]}),
        ),
        (
            "process-two-items",
            "process",
            json!({"wall_loops": ["3", "4"]}),
        ),
        (
            "process-fuzzy-skin",
            "process",
            json!({"fuzzy_skin": ["disabled_fuzzy"]}),
        ),
        (
            "filament-bridge-fan",
            "filament",
            json!({"bridge_fan_speed": ["80"]}),
        ),
        (
            "filament-nil",
            "filament",
            json!({"filament_retraction_length": ["nil"]}),
        ),
        (
            "filament-nested-temperature",
            "filament",
            json!({"nozzle_temperature": ["221,222"]}),
        ),
        (
            "filament-start-gcode",
            "filament",
            json!({"filament_start_gcode": ["; a \"q\"; b\\n"]}),
        ),
    ]
}

fn config_block(gcode: &str) -> BTreeMap<String, String> {
    let start = gcode
        .find("; CONFIG_BLOCK_START\n")
        .expect("config block start");
    let body = &gcode[start + "; CONFIG_BLOCK_START\n".len()..];
    let end = body.find("; CONFIG_BLOCK_END").expect("config block end");
    body[..end]
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("; ")?;
            let (key, value) = rest.split_once(" = ")?;
            Some((key.to_owned(), value.to_owned()))
        })
        .collect()
}

fn assert_preset_case(runner: &OrcaRunner, label: &str, preset: &str, edits: &Value) {
    let root = work_root(&format!("preset-array-{label}-"));
    let stl_dir = repo_root().join(STL_DIR);
    let argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--load-filaments".into(),
        "filament.json".into(),
        "--slice".into(),
        "0".into(),
        "--export-settings".into(),
        "out/settings.json".into(),
        "--outputdir".into(),
        "out".into(),
        stl_dir.join("cube10.stl").into_os_string(),
    ];
    let (native, ares) = run_both(runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        let empty = json!({});
        for (name, file, preset_edits) in [
            (
                "machine.json",
                "machine.json",
                if preset == "machine" { edits } else { &empty },
            ),
            (
                "process.json",
                "process.json",
                if preset == "process" { edits } else { &empty },
            ),
            (
                "filament.json",
                "filament_1.json",
                if preset == "filament" { edits } else { &empty },
            ),
        ] {
            let mut map: Map<String, Value> =
                serde_json::from_slice(&fs::read(stl_dir.join(file)).unwrap()).unwrap();
            for (key, value) in preset_edits.as_object().unwrap() {
                map.insert(key.clone(), value.clone());
            }
            fs::write(
                cwd.join(name),
                serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
            )
            .unwrap();
        }
    });
    assert_eq!(
        ares.code, native.code,
        "{label}: exit code mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    assert_eq!(
        ares.result_json, native.result_json,
        "{label}: result.json mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    if native.code != Some(0) {
        return;
    }
    let native_cfg = super::read_json_map(&native.cwd.join("out/settings.json"));
    let ares_cfg = super::read_json_map(&ares.cwd.join("out/settings.json"));
    assert_eq!(
        ares_cfg, native_cfg,
        "{label}: exported settings mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    let native_gcode = fs::read_to_string(native.cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read_to_string(ares.cwd.join("out/plate_1.gcode")).unwrap();
    assert_eq!(
        config_block(&ares_gcode),
        config_block(&native_gcode),
        "{label}: G-code config block mismatch"
    );
}

fn assert_group(group: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, preset, edits) in
        preset_cases()
            .into_iter()
            .filter(|(label, preset, _)| match group {
                "machine" => label.starts_with("machine-"),
                "process-array" => {
                    *preset == "process"
                        && matches!(
                            *label,
                            "process-wall-filament"
                                | "process-sparse-filament"
                                | "process-enable-wipe-tower"
                                | "process-support-angle"
                                | "process-ensure-vertical"
                                | "process-counterbore"
                                | "process-wall-infill-order-array"
                        )
                }
                "process-value" => {
                    *preset == "process"
                        && !matches!(
                            *label,
                            "process-wall-filament"
                                | "process-sparse-filament"
                                | "process-enable-wipe-tower"
                                | "process-support-angle"
                                | "process-ensure-vertical"
                                | "process-counterbore"
                                | "process-wall-infill-order-array"
                        )
                }
                "filament" => *preset == "filament",
                _ => unreachable!("known group"),
            })
    {
        assert_preset_case(&runner, label, preset, &edits);
    }
}

#[test]
fn load_settings_machine_preset_arrays_match_native() {
    assert_group("machine");
}

#[test]
fn load_settings_process_legacy_array_keys_match_native() {
    assert_group("process-array");
}

#[test]
fn load_settings_process_value_arrays_match_native() {
    assert_group("process-value");
}

#[test]
fn load_filaments_preset_arrays_match_native() {
    assert_group("filament");
}

fn resave_with_native(
    runner: &OrcaRunner,
    root: &Path,
    stl_dir: &Path,
    preset: &str,
    edits: &Value,
) -> Option<Vec<u8>> {
    let cwd = root.join("resave");
    fs::create_dir_all(&cwd).unwrap();
    let empty = json!({});
    for (name, file, preset_edits) in [
        (
            "machine.json",
            "machine.json",
            if preset == "machine" { edits } else { &empty },
        ),
        (
            "process.json",
            "process.json",
            if preset == "process" { edits } else { &empty },
        ),
        (
            "filament.json",
            "filament_1.json",
            if preset == "filament" { edits } else { &empty },
        ),
    ] {
        let mut map: Map<String, Value> =
            serde_json::from_slice(&fs::read(stl_dir.join(file)).unwrap()).unwrap();
        for (key, value) in preset_edits.as_object().unwrap() {
            map.insert(key.clone(), value.clone());
        }
        fs::write(
            cwd.join(name),
            serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
        )
        .unwrap();
    }
    let output = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&cwd)
            .args([
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "--export-3mf",
                "saved.3mf",
            ])
            .arg(stl_dir.join("cube10.stl")),
    );
    if !output.status.success() {
        return None;
    }
    Some(fs::read(cwd.join("saved.3mf")).unwrap())
}

#[test]
fn saved_project_settings_match_native_after_preset_array_load() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl_dir = repo_root().join(STL_DIR);
    for (label, preset, edits) in preset_cases() {
        let root = work_root(&format!("saved-preset-array-{label}-"));
        let Some(saved) = resave_with_native(&runner, &root, &stl_dir, preset, &edits) else {
            continue;
        };
        let argv: Vec<OsString> = vec![
            "--export-settings".into(),
            "out/settings.json".into(),
            "--outputdir".into(),
            "out".into(),
            "input.3mf".into(),
        ];
        let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
            fs::create_dir_all(cwd.join("out")).unwrap();
            fs::write(cwd.join("input.3mf"), &saved).unwrap();
        });
        assert_eq!(
            native.code,
            Some(0),
            "{label}: native stderr:\n{}",
            native.stderr
        );
        assert_eq!(
            ares.code, native.code,
            "{label}: saved 3MF exit code mismatch\nnative stderr:\n{}\nares stderr:\n{}",
            native.stderr, ares.stderr
        );
        assert_eq!(
            ares.result_json, native.result_json,
            "{label}: saved 3MF result.json mismatch"
        );
        assert_eq!(
            super::read_json_map(&ares.cwd.join("out/settings.json")),
            super::read_json_map(&native.cwd.join("out/settings.json")),
            "{label}: saved 3MF emitted settings mismatch"
        );
    }
}
