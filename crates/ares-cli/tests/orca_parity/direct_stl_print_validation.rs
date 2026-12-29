#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, os::unix::fs::symlink, path::Path};

use serde_json::{Value, json};

use super::{cli_no_check, direct_stl_slice::square_stl};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const WIDTH: &str = "Line width too small";
const RELATIVE_E: &str = "Relative extruder addressing requires resetting the extruder position at each layer to prevent loss of floating point accuracy. Add \"G92 E0\" to layer_gcode.";
const ABSOLUTE_E: &str = "\"G92 E0\" was found in before_layer_change_gcode, which is incompatible with absolute extruder addressing.";

const PET_CF: &str = "OrcaFilamentLibrary/filament/3D-Fuel/3D-Fuel PET CF @System.json";
const ANYCUBIC_PLA: &str = "Anycubic/filament/Generic PLA @Anycubic.json";

macro_rules! stock_rejections {
    ($reason:expr; $($name:ident: ($vendor:expr, $machine:expr, $process:expr, $filament:expr);)+) => {
        $(
            #[test]
            fn $name() {
                reject(($vendor, $machine, $process, $filament), $reason);
            }
        )+
    };
}

stock_rejections! {
    WIDTH;
    cr10_se_rejects_a_bridge_width_below_the_applied_minimum: (
        "Creality", "Creality CR-10 SE 0.2 nozzle", "0.20mm Standard @Creality CR10SE 0.2", PET_CF
    );
    ender_3_rejects_a_line_width_below_the_applied_minimum: (
        "Creality", "Creality Ender-3 0.2 nozzle", "0.20mm Standard @Creality Ender3 0.2", PET_CF
    );
    ender_3_pro_rejects_a_line_width_below_the_applied_minimum: (
        "Creality", "Creality Ender-3 Pro 0.2 nozzle", "0.20mm Standard @Creality Ender3 Pro 0.2",
        "Creality/filament/Generic PLA @Creality.json"
    );
    ender_3_s1_plus_rejects_a_line_width_below_the_applied_minimum: (
        "Creality", "Creality Ender-3 S1 Plus 0.2 nozzle", "0.20mm Standard @Creality Ender3S1Plus 0.2", PET_CF
    );
    ender_3_v3_ke_rejects_a_line_width_below_the_applied_minimum: (
        "Creality", "Creality Ender-3 V3 KE 0.2 nozzle", "0.20mm Standard @Creality Ender3V3KE", PET_CF
    );
    ender_3_v3_se_rejects_a_line_width_below_the_applied_minimum: (
        "Creality", "Creality Ender-3 V3 SE 0.2 nozzle", "0.20mm Standard @Creality Ender3V3SE 0.2",
        "Creality/filament/Generic PLA @Creality Ender-3V3-all.json"
    );
    lk10_rejects_a_line_width_below_the_applied_minimum: (
        "LONGER", "LONGER LK10 (0.2 nozzle)", "0.20mm Standard @LONGER LK10 (0.2 nozzle)", PET_CF
    );
    lk10_plus_rejects_a_line_width_below_the_applied_minimum: (
        "LONGER", "LONGER LK10 Plus (0.2 nozzle)", "0.20mm Standard @LONGER LK10 Plus (0.2 nozzle)", PET_CF
    );
}

stock_rejections! {
    RELATIVE_E;
    kobra_max_requires_a_layer_reset_in_relative_extrusion: (
        "Anycubic", "Anycubic Kobra Max 0.4 nozzle", "0.20mm Standard @Anycubic KobraMax", ANYCUBIC_PLA
    );
    kobra_plus_requires_a_layer_reset_in_relative_extrusion: (
        "Anycubic", "Anycubic Kobra Plus 0.4 nozzle", "0.20mm Standard @Anycubic KobraPlus", ANYCUBIC_PLA
    );
    vyper_requires_a_layer_reset_in_relative_extrusion: (
        "Anycubic", "Anycubic Vyper 0.4 nozzle", "0.20mm Standard @Anycubic Vyper", ANYCUBIC_PLA
    );
    d12_300_requires_a_layer_reset_in_relative_extrusion: (
        "Wanhao", "Wanhao D12-300 0.4 nozzle", "0.15mm Optimal @Wanhao D12-300",
        "OrcaFilamentLibrary/filament/Generic PLA @System.json"
    );
}

stock_rejections! {
    ABSOLUTE_E;
    dremel_3d40_rejects_a_layer_reset_in_absolute_extrusion: (
        "Dremel", "Dremel 3D40 0.4 nozzle", ".20mm Standard @Dremel 3D40 0.4",
        "Dremel/filament/Generic PLA @Dremel 3D40 all.json"
    );
    dremel_3d45_rejects_a_layer_reset_in_absolute_extrusion: (
        "Dremel", "Dremel 3D45 0.4 nozzle", ".20mm Standard @Dremel 3D45 0.4",
        "Dremel/filament/Generic PLA @Dremel 3D45 all.json"
    );
}

fn reject(presets: (&str, &str, &str, &str), reason: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_dir();
    let cube = root.join("cube20.stl");
    fs::write(&cube, square_stl([-10.0, -10.0], 20.0, 20.0)).unwrap();
    let argv = slice_args(
        &root,
        presets,
        &[
            ("enable_prime_tower", json!("0")),
            ("line_width", json!("90%")),
        ],
        (&["--slice", "1"], &cube),
    );
    let (native, ares) = run_pair(&runner, &root, &argv);
    assert_eq!(native.status.code(), Some(205), "Native exit at {root:?}");
    assert_eq!(native.stderr, format!("{reason}\n").as_bytes(), "{root:?}");
    let native_report = report(&root, "native");
    let parsed: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(parsed["return_code"], -51, "{root:?}");
    let expected_inventory = ["result.json"];
    assert_eq!(
        cli_no_check::inventory(&root.join("native/cwd/out")),
        expected_inventory,
        "{root:?}"
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        cli_no_check::inventory(&root.join("ares/cwd/out")),
        expected_inventory,
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&report(&root, "ares")),
        result_comparison_bytes(&native_report),
        "result.json at {root:?}"
    );
}

#[test]
fn direct_stl_accepts_a_post_process_value_in_loaded_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_dir();
    let cube = crate::runner::repo_root().join("tests/parity/cube10.stl");
    let argv = slice_args(
        &root,
        (
            "Snapmaker",
            "Snapmaker U1 (0.4 nozzle)",
            "0.20 Standard @Snapmaker U1 (0.4 nozzle)",
            "Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json",
        ),
        &[("post_process", json!([""]))],
        (&["--arrange", "1", "--slice", "0"], &cube),
    );
    let (native, ares) = run_pair(&runner, &root, &argv);
    assert_eq!(native.status.code(), Some(0), "Native exit at {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}"
    );
    for engine in ["native", "ares"] {
        let parsed: Value = serde_json::from_slice(&report(&root, engine)).unwrap();
        assert_eq!(parsed["return_code"], 0, "{engine} at {root:?}");
    }
    let native = cli_no_check::gcode(&root.join("native/cwd"));
    let ares = cli_no_check::gcode(&root.join("ares/cwd"));
    assert!(
        !native.is_empty() && ares == native,
        "G-code differs at {root:?}"
    );
}

fn case_dir() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("direct-stl-validation-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn report(root: &Path, engine: &str) -> Vec<u8> {
    fs::read(root.join(engine).join("cwd/out/result.json")).unwrap()
}

fn run_pair(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[OsString],
) -> (std::process::Output, std::process::Output) {
    fs::write(root.join("argv.json"), serde_json::to_vec(argv).unwrap()).unwrap();
    (
        cli_no_check::run(runner.bin(), root, "native", argv),
        cli_no_check::run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv),
    )
}

fn slice_args(
    root: &Path,
    (vendor, machine, process, filament): (&str, &str, &str, &str),
    fields: &[(&str, Value)],
    (actions, cube): (&[&str], &Path),
) -> Vec<OsString> {
    let source = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let profiles = root.join("profiles");
    let process = format!("{process}.json");
    stage_process(&source, &profiles, (vendor, &process), fields);
    let machine = profiles
        .join(vendor)
        .join("machine")
        .join(format!("{machine}.json"));
    let process = profiles.join(vendor).join("process").join(&process);
    let settings = format!("{};{}", machine.display(), process.display());
    let mut args: Vec<OsString> = actions.iter().copied().map(OsString::from).collect();
    args.extend([
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        profiles.join(filament).into_os_string(),
        cube.into(),
    ]);
    args
}

fn stage_process(
    source: &Path,
    profiles: &Path,
    (vendor, filename): (&str, &str),
    fields: &[(&str, Value)],
) {
    // PresetBundle.cpp resolves inherited system presets through their adjacent manifests.
    let process_dir = profiles.join(vendor).join("process");
    fs::create_dir_all(&process_dir).unwrap();
    for name in [
        format!("{vendor}.json"),
        "OrcaFilamentLibrary.json".to_owned(),
        "OrcaFilamentLibrary".to_owned(),
    ] {
        symlink(source.join(&name), profiles.join(&name)).unwrap();
    }
    for entry in fs::read_dir(source.join(vendor)).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != "process" {
            symlink(entry.path(), profiles.join(vendor).join(entry.file_name())).unwrap();
        }
    }
    for entry in fs::read_dir(source.join(vendor).join("process")).unwrap() {
        let entry = entry.unwrap();
        let output = process_dir.join(entry.file_name());
        if entry.file_name() == filename {
            let mut staged: Value =
                serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
            for (key, value) in fields {
                staged[*key] = value.clone();
            }
            fs::write(output, serde_json::to_vec_pretty(&staged).unwrap()).unwrap();
        } else {
            symlink(entry.path(), output).unwrap();
        }
    }
}
