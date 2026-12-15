use std::{fs, io::Cursor, path::Path};

use serde_json::{Value, json};

use super::saved_template::artifact_dir;
use crate::{
    case_support::export_3mf_sliced::invoke,
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const ONE: &str = "belt-placement/precise-blocked-one-slot.3mf";
const TWO: &str = "belt-placement/precise-blocked-nearest-two-slots-slot2.3mf";
const THREE: &str = "by-object-filament-header/mixed-parts-by-object-tower.3mf";
const ROUTING: &str = "imex-plate-routing/whole-file/idex-copy-standard.3mf";
const PLATES: &str = "custom-gcode-overview/two-plates.3mf";
const CREALITY: &str = "Creality Generic PLA";
const ERROR: &str = "find_preset_vendor Could not find vendor for preset ";
const SLICE: &[&str] = &["--slice", "1", "--outputdir", "out"];

#[test]
fn renamed_filament_without_a_vendor_logs_the_original_name() {
    compare(ONE, SLICE, &[CREALITY]);
}

#[test]
fn repeated_filament_logs_once_per_slot() {
    compare(TWO, SLICE, &[CREALITY; 2]);
}

#[test]
fn three_slots_write_three_errors_to_the_requested_file() {
    compare(
        THREE,
        &[SLICE, &["--logfile", "project.log"]].concat(),
        &[CREALITY; 3],
    );
}

#[test]
fn all_plates_refresh_the_project_only_once() {
    compare(PLATES, &["--slice", "0", "--outputdir", "out"], &[CREALITY]);
}

#[test]
fn each_warning_immediately_follows_its_slot_error() {
    compare(
        ROUTING,
        &[SLICE, &["--debug", "2"]].concat(),
        &["Routing PLA 1", "Routing PLA 2"],
    );
}

#[test]
fn loading_the_first_slot_only_logs_the_retained_second_slot() {
    compare(
        ROUTING,
        &[SLICE, &["--load-filaments", "filament.json"]].concat(),
        &["Routing PLA 2"],
    );
}

#[test]
fn inherited_names_replace_the_two_project_names() {
    check(&inherited(), SLICE, &["Old PLA"]);
}

#[test]
fn listed_filaments_need_no_log() {
    compare("belt-placement/independent-heads-stock.3mf", SLICE, &[]);
}

#[test]
fn fatal_only_suppresses_missing_vendor_errors() {
    compare(ONE, &[SLICE, &["--debug", "0"]].concat(), &[]);
}

#[test]
fn saved_export_logs_before_thumbnail_generation() {
    compare(PLATES, &["--export-3mf", "saved.3mf"], &[CREALITY]);
}

#[test]
fn sliced_export_reports_the_project_vendor_miss() {
    compare(
        PLATES,
        &["--slice", "1", "--export-3mf", "saved.3mf"],
        &[CREALITY],
    );
}

#[test]
fn saved_settings_export_logs_only_the_unlisted_name() {
    compare(
        "cli-saved-unsliced-overrides/saved.3mf",
        &["--export-settings", "out/settings.json"],
        &["CR-PLA @Ender-3-all (second slot)"],
    );
}

fn input(path: &str) -> Vec<u8> {
    fs::read(repo_root().join("tests/parity").join(path)).unwrap()
}

fn inherited() -> Vec<u8> {
    let mut src = zip::ZipArchive::new(Cursor::new(input(ROUTING))).unwrap();
    let mut dst = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let file = src.by_index(i).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            dst.start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: Value = serde_json::from_reader(file).unwrap();
            config["inherits_group"] = json!(["", "CR-PLA @Ender-3-all", "Old PLA", ""]);
            serde_json::to_writer(&mut dst, &config).unwrap();
        } else {
            dst.raw_copy_file(file).unwrap();
        }
    }
    dst.finish().unwrap().into_inner()
}

fn compare(path: &str, flags: &[&str], expected: &[&str]) {
    check(&input(path), flags, expected);
}

fn check(bytes: &[u8], flags: &[&str], expected: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("project-vendor-");
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let argv = [flags, &["input.3mf"]].concat();
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), bytes).unwrap();
        if flags.contains(&"--load-filaments") {
            fs::write(cwd.join("filament.json"),json!({"type":"filament", "name":"User replacement", "from":"user", "filament_type":["PLA"], "filament_settings_id":["User replacement"], "filament_id":"GX001"}).to_string()).unwrap();
        }
        assert_eq!(invoke(bin, cwd, &argv), Some(0), "{cwd:?}");
        if flags.contains(&"--export-3mf") {
            assert!(fs::metadata(cwd.join("saved.3mf")).unwrap().len() > 0);
        } else if flags.contains(&"--export-settings") {
            assert!(fs::metadata(cwd.join("out/settings.json")).unwrap().len() > 0);
        }
    }
    let report = if flags.contains(&"--outputdir") {
        "out/result.json"
    } else {
        "result.json"
    };
    let read_report = |dir: &Path| result_comparison_bytes(&fs::read(dir.join(report)).unwrap());
    assert_eq!(read_report(&ares), read_report(&native), "{root:?}");
    if flags.contains(&"--outputdir") {
        for plate in 1..=if flags[1] == "0" { 2 } else { 1 } {
            let file = format!("out/plate_{plate}.gcode");
            compare_ordered_bytes_generator_only(
                &fs::read(native.join(&file)).unwrap(),
                &fs::read(ares.join(file)).unwrap(),
            )
            .unwrap_or_else(|error| panic!("{root:?}: {error}"));
        }
    }
    check_log(&native, &ares, flags, expected);
}

fn check_log(native: &Path, ares: &Path, flags: &[&str], names: &[&str]) {
    let path = if flags.contains(&"--logfile") {
        "project.log"
    } else {
        "00000.log"
    };
    let verbose = flags.windows(2).any(|pair| pair == ["--debug", "2"]);
    let mut prefix = String::new();
    if verbose {
        prefix.push_str("cli mode, Current OrcaSlicer Version 2.5.0\n");
    }
    for (i, name) in names.iter().enumerate() {
        prefix.push_str(&format!("{ERROR}{name}\n"));
        if verbose {
            prefix.push_str(&format!("CLI: system filament preset '{name}' not resolved (No vendor lists the preset); filament {} keeps its values\n", i+1));
        }
    }
    for dir in [native, ares] {
        if path != "00000.log" {
            assert!(!dir.join("00000.log").exists());
        }
        if prefix.is_empty() {
            assert!(!dir.join(path).exists(), "{dir:?}");
            continue;
        }
        let log =
            fs::read_to_string(dir.join(path)).unwrap_or_else(|error| panic!("{dir:?}: {error}"));
        // Thumbnail setup and verbose slice messages follow the refresh records.
        if verbose || flags.contains(&"--export-3mf") {
            let rest = log
                .strip_prefix(&prefix)
                .unwrap_or_else(|| panic!("missing ordered project diagnostics: {dir:?}"));
            assert!(
                !rest.contains(ERROR) && !rest.contains("CLI: system filament preset"),
                "{dir:?}"
            );
        } else {
            assert_eq!(log, prefix, "{dir:?}");
        }
    }
}
