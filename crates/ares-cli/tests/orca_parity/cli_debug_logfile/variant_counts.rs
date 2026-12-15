use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, export_3mf_sliced::invoke},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const GENERATED: &str = "generated-printer-ids/input.3mf";
const INCOMPLETE: &str =
    "per-head-retraction-column/x2d_pla_generated_printer_ids_incomplete_map.3mf";
const COMPLETE: &str = "per-head-retraction-column/x2d_pla_direct_nozzle_slot.3mf";
const SLICE: &[&str] = &["--slice", "1", "--outputdir", "out"];
const MISMATCH: &str = "update_non_diff_values_to_base_config size of printer_extruder_variant = 4, not equal to size of printer_extruder_id = 2\n";

#[test]
fn generated_ids_log_the_saved_counts() {
    compare(GENERATED, &[], SLICE, MISMATCH);
}

#[test]
fn incomplete_map_logs_once() {
    compare(INCOMPLETE, &[], SLICE, MISMATCH);
}

#[test]
fn complete_map_needs_no_log() {
    compare(COMPLETE, &[], SLICE, "");
}

#[test]
fn all_plates_refresh_the_printer_once() {
    compare(
        GENERATED,
        &[],
        &["--slice", "0", "--outputdir", "out"],
        MISMATCH,
    );
}

#[test]
fn printer_error_follows_filaments_and_precedes_process() {
    let vendor = "find_preset_vendor Could not find vendor for preset";
    compare(
        GENERATED,
        &[
            "--filament-settings-id",
            "Routing PLA 1;Routing PLA 2",
            "--print-settings-id",
            "Missing Process",
        ],
        SLICE,
        &format!(
            "{vendor} Routing PLA 1\n{vendor} Routing PLA 2\n{MISMATCH}{vendor} Missing Process\n"
        ),
    );
}

#[test]
fn incompatible_process_stops_before_printer_refresh() {
    compare(
        GENERATED,
        &["--printer-settings-id", "Unknown Machine"],
        SLICE,
        "",
    );
}

#[test]
fn fatal_only_suppresses_the_mismatch() {
    compare(GENERATED, &[], &[SLICE, &["--debug", "0"]].concat(), "");
}

#[test]
fn explicit_error_level_redirects_the_mismatch() {
    compare(
        GENERATED,
        &[],
        &[SLICE, &["--debug", "1", "--logfile", "logs/printer.log"]].concat(),
        MISMATCH,
    );
}

#[test]
fn replacing_a_filament_keeps_the_printer_check() {
    let path = repo_root().join("tests/parity/cli-explicit-machine-limits/filament.json");
    compare(
        GENERATED,
        &[],
        &[SLICE, &["--load-filaments", path.to_str().unwrap()]].concat(),
        MISMATCH,
    );
}

#[test]
fn settings_export_keeps_the_saved_counts() {
    compare(
        GENERATED,
        &[],
        &["--export-settings", "out/settings.json"],
        MISMATCH,
    );
}

#[test]
fn saved_export_logs_before_thumbnails() {
    compare(GENERATED, &[], &["--export-3mf", "export.3mf"], MISMATCH);
}

#[test]
fn sliced_export_checks_the_printer_once() {
    compare(
        GENERATED,
        &[],
        &["--slice", "1", "--export-3mf", "export.3mf"],
        MISMATCH,
    );
}

fn compare(source: &str, save_flags: &[&str], flags: &[&str], expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("printer-variant-");
    let save = root.join("save/cwd");
    fs::create_dir_all(&save).unwrap();
    let path = repo_root().join("tests/parity").join(source);
    let save_args = [
        &["--export-3mf", "saved.3mf"][..],
        save_flags,
        &[path.to_str().unwrap()],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &save, &save_args), Some(0), "{root:?}");
    let input = fs::read(save.join("saved.3mf")).unwrap();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let args = [flags, &["input.3mf"]].concat();
    let refused = save_flags.contains(&"--printer-settings-id");
    let exit = if refused { 239 } else { 0 };
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, cwd, &args), Some(exit), "{cwd:?}");
        assert_eq!(fs::read(cwd.join("input.3mf")).unwrap(), input);
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{root:?}"
        );
    }
    if flags.contains(&"--export-settings") {
        let settings = |dir: &Path| fs::read(dir.join("out/settings.json")).unwrap();
        assert_eq!(settings(&native), settings(&ares), "{root:?}");
    } else {
        let report = if flags.contains(&"--outputdir") {
            "out/result.json"
        } else {
            "result.json"
        };
        let read = |dir: &Path| result_comparison_bytes(&fs::read(dir.join(report)).unwrap());
        assert_eq!(read(&native), read(&ares), "{root:?}");
    }
    if !refused && flags.contains(&"--outputdir") {
        let gcode = |dir: &Path| fs::read(dir.join("out/plate_1.gcode")).unwrap();
        compare_ordered_bytes_generator_only(&gcode(&native), &gcode(&ares))
            .unwrap_or_else(|e| panic!("{root:?}: {e}"));
    }
    for dir in [&native, &ares] {
        check_log(dir, flags, refused, expected);
    }
    if !refused {
        assert_eq!(inventory(&native), inventory(&ares), "{root:?}");
    }
}

fn check_log(dir: &Path, flags: &[&str], refused: bool, expected: &str) {
    let log = flags
        .windows(2)
        .find(|pair| pair[0] == "--logfile")
        .map_or("00000.log", |pair| pair[1]);
    let file = dir.join(log);
    if log != "00000.log" {
        assert!(!dir.join("00000.log").exists());
    }
    if refused {
        // Native can log the process refusal itself before the printer lookup.
        assert!(!dir.join("out/plate_1.gcode").exists());
        if file.exists() {
            assert!(
                !fs::read_to_string(file)
                    .unwrap()
                    .contains("printer_extruder_variant")
            );
        }
    } else if expected.is_empty() {
        assert!(!file.exists(), "{file:?}");
    } else {
        let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file:?}: {e}"));
        if flags.contains(&"--export-3mf") {
            assert!(fs::metadata(dir.join("export.3mf")).unwrap().len() > 0);
            // Headless thumbnail setup can add diagnostics after project refresh.
            let rest = text
                .strip_prefix(expected)
                .unwrap_or_else(|| panic!("{file:?}: {text}"));
            assert!(!rest.contains("printer_extruder_variant"), "{file:?}");
        } else {
            assert_eq!(text, expected, "{file:?}");
        }
    }
}
