//! OrcaSlicer.cpp:3005 publishes upward machines before validate(true):4272–4278.
//! Covers missing metadata, wrong error channels, extra timing masks and move-file leakage.

use std::fs;

use crate::{
    native_wall_clock::result_comparison_bytes,
    presets::VendorProfiles,
    runner::{self, EarlyExit, OrcaRunner},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[test]
fn cli_invalid_values_preserves_upward_machines() {
    invalid_values(false);
}

#[test]
fn cli_invalid_values_dump_moves_preserves_upward_machines() {
    invalid_values(true);
}

fn invalid_values(dump_moves: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-upward-invalid-values-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = fs::read(
        runner::repo_root().join("tests/parity/cli-upward-invalid-values/firmware-wipe.3mf"),
    )
    .unwrap();
    let input_sha = Sha256::digest(&input)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(
        input_sha,
        "5f7adc3f35fdb9a06ee98964178990cd41906ee1610ef7e4e0114f716daced29"
    );
    let input_path = root.join("firmware-wipe.3mf");
    fs::write(&input_path, &input).unwrap();
    fs::write(root.join("input.sha256"), &input_sha).unwrap();
    let native = runner
        .early_cli_reference(&input_path, EarlyExit::InvalidValues)
        .unwrap();
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("native.result.json"), &native.result_json).unwrap();
    fs::copy(
        native.directory.join("receipt.json"),
        root.join("native.receipt.json"),
    )
    .unwrap();
    let native_json: Value = serde_json::from_slice(&native.result_json).unwrap();
    assert_eq!(native_json["return_code"], -18);
    assert_eq!(
        native_json["upward_compatible_machine"],
        json!(["Bambu Lab H2D Pro 0.4 nozzle"])
    );
    // OrcaSlicer.cpp:258–259 leaves these members uninitialized.
    // They are read at :555–556 before the first assignment at :6294.
    let timing_exception = ["prepare_time", "export_time"];
    let mut expected = native_json.clone();
    for field in timing_exception {
        expected[field] = json!(0);
    }
    let comparable = result_comparison_bytes(&native.result_json);
    assert_eq!(
        serde_json::from_slice::<Value>(&comparable).unwrap(),
        expected
    );
    fs::write(root.join("native.comparison.json"), &comparable).unwrap();
    let output = root.join("ares");
    fs::create_dir(&output).unwrap();
    let gcode = output.join("plate_1.gcode");
    let moves = output.join("moves.csv");
    let profiles = VendorProfiles::load(
        &runner::repo_root().join("OrcaSlicer/resources/profiles"),
        "BBL",
    )
    .unwrap();
    let stock = profiles.machine("Bambu Lab H2D 0.4 nozzle").unwrap();
    assert_eq!(
        stock["upward_compatible_machine"],
        native_json["upward_compatible_machine"]
    );
    // Invoke the default plain-project entry without the adapter's implicit catalog refresh.
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_ares"));
    command.args(["slice", "-o"]).arg(&gcode);
    if dump_moves {
        command.arg("--dump-moves").arg(&moves);
    }
    let cli = command.arg(&input_path).output().unwrap();
    fs::write(root.join("ares.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &cli.stderr).unwrap();
    fs::write(root.join("ares.exit"), format!("{:?}\n", cli.status.code())).unwrap();
    let ares = fs::read(output.join("result.json")).unwrap();
    let ares_json: Value = serde_json::from_slice(&ares).unwrap();
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": input_sha,
            "dump_moves": dump_moves,
            "timing_exception": timing_exception,
            "native_raw": native_json,
            "ares_raw": ares_json,
            "whole_result_equal_except_authorized_timings": ares == comparable,
            "stdout_equal": cli.stdout == native.stdout,
            "stderr_equal": cli.stderr == native.stderr,
            "gcode_absent": !gcode.exists(),
            "moves_absent": !moves.exists(),
        }))
        .unwrap(),
    )
    .unwrap();
    eprintln!("upward invalid-values witness: artifacts {root:?}");
    assert_eq!(cli.status.code(), Some(238), "{root:?}");
    assert_eq!(cli.stdout, native.stdout, "{root:?}");
    assert_eq!(cli.stderr, native.stderr, "{root:?}");
    assert!(!gcode.exists() && !moves.exists(), "{root:?}");
    for field in timing_exception {
        assert_eq!(ares_json[field], 0, "deterministic Ares {field}: {root:?}");
    }
    assert_eq!(
        ares, comparable,
        "all result fields/bytes, except only prepare_time/export_time: {root:?}"
    );
}

#[test]
fn cli_invalid_values_non_slice_routes_keep_upward_machines() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = runner::repo_root();
    let stock = repo.join("tests/parity/cli-upward-invalid-values/firmware-wipe.3mf");
    let preset_dir = repo.join("tests/parity/cli-explicit-machine-limits");
    let preset_args: Vec<String> = [format!(
        "{};{}",
        preset_dir.join("machine.json").display(),
        preset_dir.join("process.json").display()
    )]
    .into_iter()
    .collect();
    for (mode, presets) in [("plain", Vec::<String>::new()), ("preset", preset_args)] {
        for (route, extra) in [
            ("export-stl", vec!["--export-stl", "--outputdir", "out"]),
            (
                "export-settings",
                vec!["--export-settings", "s.json", "--outputdir", "out"],
            ),
            (
                "export-3mf",
                vec!["--export-3mf", "o.3mf", "--outputdir", "out"],
            ),
            ("inspect-mesh", vec!["--inspect-mesh", "--outputdir", "out"]),
            ("info", vec!["--info", "--outputdir", "out"]),
            ("slice", vec!["--slice", "0", "--outputdir", "out"]),
        ] {
            let root = tempfile::Builder::new()
                .prefix(&format!("cli-upward-route-{mode}-{route}-"))
                .tempdir()
                .unwrap();
            let n = root.path().join("native");
            let a = root.path().join("ares");
            for dir in [&n, &a] {
                fs::create_dir_all(dir.join("out")).unwrap();
                fs::copy(&stock, dir.join("firmware-wipe.3mf")).unwrap();
            }
            let mut args: Vec<String> = Vec::new();
            if !presets.is_empty() {
                args.extend([
                    "--load-settings".to_owned(),
                    presets[0].clone(),
                    "--load-filaments".to_owned(),
                    preset_dir.join("filament.json").display().to_string(),
                ]);
            }
            args.extend(extra.iter().map(|value| (*value).to_owned()));
            args.push("firmware-wipe.3mf".to_owned());
            let mut native_cmd = std::process::Command::new(runner.bin());
            native_cmd
                .current_dir(&n)
                .args(&args)
                .env("LC_ALL", "C")
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY");
            let native = crate::runner::native_command::run(
                &mut native_cmd,
                &root.path().join(format!("receipt-{route}")),
            );
            let ares = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
                .current_dir(&a)
                .args(&args)
                .env("LC_ALL", "C")
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .output()
                .unwrap();
            assert_eq!(
                ares.status.code(),
                native.status.code(),
                "{mode} {route}: {:?}",
                root.path()
            );
            assert_eq!(ares.stdout, native.stdout, "{mode} {route} stdout");
            assert_eq!(ares.stderr, native.stderr, "{mode} {route} stderr");
            let n_result = fs::read(n.join("out/result.json")).unwrap();
            let a_result = fs::read(a.join("out/result.json")).unwrap();
            let n_json: Value = serde_json::from_slice(&n_result).unwrap();
            let a_json: Value = serde_json::from_slice(&a_result).unwrap();
            assert_eq!(
                a_json["upward_compatible_machine"], n_json["upward_compatible_machine"],
                "{mode} {route}"
            );
            assert_eq!(
                result_comparison_bytes(&a_result),
                result_comparison_bytes(&n_result),
                "{mode} {route} result"
            );
        }
    }
}

#[test]
fn cli_uptodate_route_keeps_upward_machines() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-upward-uptodate-")
        .tempdir()
        .unwrap();
    let n = root.path().join("native");
    let a = root.path().join("ares");
    let stock = runner::repo_root()
        .join("tests/parity/validation/print-bed-two-plates-skip-points-off.3mf");
    for dir in [&n, &a] {
        fs::create_dir_all(dir).unwrap();
        fs::copy(&stock, dir.join("input.3mf")).unwrap();
    }
    let args = ["--uptodate", "--enable-timelapse", "input.3mf"];
    let mut native_cmd = std::process::Command::new(runner.bin());
    native_cmd
        .current_dir(&n)
        .args(args)
        .env("LC_ALL", "C")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    let native = crate::runner::native_command::run(&mut native_cmd, &root.path().join("receipt"));
    let ares = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&a)
        .args(args)
        .env("LC_ALL", "C")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert_eq!(ares.status.code(), native.status.code());
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(
        result_comparison_bytes(&fs::read(a.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(n.join("result.json")).unwrap())
    );
}
