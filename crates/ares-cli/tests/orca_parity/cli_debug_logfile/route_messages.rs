use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const PROJECT: &str = "interface-shells/two-region-prism.3mf";
const MODEL: &str = "cube10.stl";
const MISSES: &str = "operator():3062, can not get printer_extruder_variant or printer_extruder_id from new config\noperator():3062, can not get print_extruder_variant or print_extruder_id from new config\n";
const VENDOR: &str = "find_preset_vendor Could not find vendor for preset Creality Generic PLA\n";
const SMALL_BED: &str = "--printable-area=0x0,5x0,5x5,0x5";

#[test]
fn a_saved_refresh_logs_the_missing_variants_on_every_route() {
    let expected = format!("{VENDOR}{VENDOR}{MISSES}");
    for (flags, exit) in [
        (&["--slice", "0"][..], 0),
        (&["--slice", "9"], 254),
        (&["--slice", "1", "--export-3mf", "x.3mf"], 0),
        (&["--export-settings", "s.json"], 0),
        (&["--export-3mf", "missing/x.3mf"], 243),
        (&["--info"], 0),
    ] {
        compare(
            PROJECT,
            &[&["--uptodate"], flags].concat(),
            (exit, &expected),
        );
    }
}

#[test]
fn a_refused_process_ends_the_refresh_before_the_variants() {
    let process = repo_root().join("tests/parity/direct-stl-process-compatibility/process.json");
    for route in [&["--slice", "1"][..], &["--export-settings", "s.json"]] {
        compare(
            PROJECT,
            &[
                &["--uptodate", "--load-settings", process.to_str().unwrap()],
                route,
            ]
            .concat(),
            (
                239,
                &format!("{VENDOR}{VENDOR}run 3001: process not compatible with printer.\n"),
            ),
        );
    }
}

#[test]
fn a_model_refresh_logs_the_variants_no_file_replaces() {
    let presets = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let machine = presets.join("machine.json");
    let process = presets.join("process.json");
    let printer = MISSES.split_inclusive('\n').next().unwrap();
    let print = MISSES.split_inclusive('\n').next_back().unwrap();
    for (flags, exit, expected) in [
        (&["--slice", "1"][..], 205, MISSES),
        (&["--slice", "9"], 0, MISSES),
        (&["--export-settings", "s.json"], 0, MISSES),
        (&["--export-3mf", "missing/x.3mf"], 243, MISSES),
        (&["--info"], 0, MISSES),
        (
            &[
                "--export-settings",
                "s.json",
                "--load-settings",
                machine.to_str().unwrap(),
            ],
            0,
            print,
        ),
        (
            &[
                "--export-settings",
                "s.json",
                "--load-settings",
                process.to_str().unwrap(),
            ],
            0,
            printer,
        ),
    ] {
        compare(MODEL, &[&["--uptodate"], flags].concat(), (exit, expected));
    }
    compare(
        "convert-unit-inputs/plain.3mf",
        &["--uptodate", "--export-settings", "s.json"],
        (0, MISSES),
    );
}

#[test]
fn info_logs_the_missing_vendors() {
    compare(PROJECT, &["--info"], (0, &format!("{VENDOR}{VENDOR}")));
}

#[test]
fn a_filament_replacement_logs_the_other_vendor_before_the_settings_export() {
    let filament = repo_root().join("tests/parity/direct-stl-process-compatibility/filament.json");
    compare(
        PROJECT,
        &[
            "--export-settings",
            "s.json",
            "--load-filaments",
            filament.to_str().unwrap(),
        ],
        (0, VENDOR),
    );
}

#[test]
fn model_repetitions_are_refused_in_the_log() {
    for selection in ["0", "1"] {
        compare(
            MODEL,
            &["--slice", selection, "--repetitions", "2"],
            (
                254,
                "Invalid params: can not set repetitions when slice all.\n",
            ),
        );
    }
}

#[test]
fn a_model_export_logs_the_refused_slice() {
    for selection in ["0", "1"] {
        compare(
            MODEL,
            &["--slice", selection, "--export-3mf", "x.3mf"],
            (205, "got error when validate: Relative extruder addressing"),
        );
    }
}

#[test]
fn a_model_outside_the_bed_names_the_missing_rotations() {
    for flags in [
        &["--slice", "0"][..],
        &["--slice", "1"],
        &["--slice", "1", "--arrange", "0"],
        &["--slice", "1", "--allow-rotations"],
        &["--slice", "1", "--export-3mf", "x.3mf"],
    ] {
        compare(
            MODEL,
            &[flags, &[SMALL_BED]].concat(),
            (206, "plate 1: Nothing to be sliced"),
        );
    }
}

#[test]
fn a_saved_value_of_a_wrong_type_is_logged_on_every_route() {
    let root = artifact_dir("route-messages-input-");
    let prism = repo_root().join("tests/parity").join(PROJECT);
    for (label, key, value) in [
        ("array", "z_hop", json!([0.4])),
        ("type", "wall_loops", json!(2)),
    ] {
        let input = root.join(format!("{label}.3mf"));
        rewrite_settings(&prism, &input, key, &value);
        let expected = format!(
            "load_from_json: parse _temp_3.config error, invalid json {label} for {key}\n{VENDOR}{VENDOR}"
        );
        for (flags, exit) in [
            (&["--slice", "0"][..], 0),
            (&["--slice", "1"], 0),
            (&["--slice", "9"], 254),
            (&["--export-settings", "s.json"], 0),
            (&["--export-3mf", "missing/x.3mf"], 243),
            (&["--info"], 0),
        ] {
            compare(input.to_str().unwrap(), flags, (exit, &expected));
        }
    }
}

fn rewrite_settings(from: &Path, to: &Path, key: &str, value: &Value) {
    let mut input = zip::ZipArchive::new(fs::File::open(from).unwrap()).unwrap();
    let mut output = zip::ZipWriter::new(fs::File::create(to).unwrap());
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[key] = value.clone();
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap();
}

/// The settings member is unpacked below a directory named after the time and the process.
fn without_temporary_path(log: &str) -> String {
    log.split_inclusive('\n')
        .map(|line| match line.split_once("/_temp_3.config") {
            Some((_, rest)) => format!("load_from_json: parse _temp_3.config{rest}"),
            None => line.to_owned(),
        })
        .collect()
}

fn compare(input: &str, flags: &[&str], (exit, expected): (i32, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("route-messages-");
    let input = repo_root().join("tests/parity").join(input);
    let args = [flags, &["--outputdir", "out", input.to_str().unwrap()]].concat();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(exit), "{cwd:?}");
    }
    let log = |cwd: &Path| {
        without_temporary_path(&fs::read_to_string(cwd.join("00000.log")).unwrap_or_default())
    };
    assert!(log(&native).starts_with(expected), "{root:?}");
    if flags.contains(&"--export-3mf") && matches!(exit, 0 | 243) {
        // Headless thumbnail setup can add diagnostics on Native.
        assert!(log(&ares).starts_with(expected), "{root:?}");
    } else {
        assert_eq!(log(&native), log(&ares), "{root:?}");
    }
    assert_eq!(inventory(&native), inventory(&ares), "{root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read_to_string(root.join("native").join(channel)).unwrap(),
            fs::read_to_string(root.join("ares").join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    let report = |cwd: &Path| {
        fs::read(cwd.join("out/result.json"))
            .ok()
            .map(|bytes| result_comparison_bytes(&bytes))
    };
    assert_eq!(report(&native), report(&ares), "{root:?}");
}
