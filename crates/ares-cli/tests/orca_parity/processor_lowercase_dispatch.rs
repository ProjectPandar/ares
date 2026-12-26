//! E2E parity for `GCodeProcessor.cpp:2835-2921` Pass-1 lowercase command dispatch.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::case_support::export_3mf_sliced::{comparator, invoke};
use crate::runner::{OrcaRunner, repo_root};

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const H2C: &str = "tests/parity/bbl-type1-tower/h2c-direct-filament-end-max-layer-z.3mf";
const TWO_FILAMENTS: &str = "tests/parity/bridge-fan-requests/x1c-two-filaments.3mf";

#[test]
fn lower_g29_matches_native() {
    check_gcode(
        "lower-g29",
        ENDER3,
        &[("machine_start_gcode", json!("G28\ng29\n"))],
    );
}

#[test]
fn bbl_lower_m622_and_m623_matches_native() {
    check_gcode(
        "bbl-lower-m622-m623",
        H2C,
        &[("machine_start_gcode", json!("G28\nm622 J1\nG29\nm623\n"))],
    );
}

#[test]
fn bbl_upper_m622_lower_m623_matches_native() {
    check_gcode(
        "bbl-upper-m622-lower-m623",
        H2C,
        &[("machine_start_gcode", json!("G28\nM622 J1\nm623\nG29\n"))],
    );
}

#[test]
fn bbl_upper_m622_lower_g29_matches_native() {
    check_gcode(
        "bbl-upper-m622-lower-g29",
        H2C,
        &[("machine_start_gcode", json!("G28\nM622 J1\ng29\nM623\n"))],
    );
}

#[test]
fn lower_t1_and_t0_matches_native() {
    check_gcode(
        "lower-t1-t0",
        TWO_FILAMENTS,
        &[
            ("single_extruder_multi_material", json!("1")),
            ("machine_load_filament_time", json!("20")),
            ("machine_unload_filament_time", json!("30")),
            (
                "machine_start_gcode",
                json!("G28\nT0\nt1\nG1 X100 Y100 E10 F600\nt0\n"),
            ),
        ],
    );
}

#[test]
fn lower_m1020_matches_native() {
    check_gcode(
        "lower-m1020",
        TWO_FILAMENTS,
        &[
            ("single_extruder_multi_material", json!("1")),
            ("machine_load_filament_time", json!("20")),
            ("machine_unload_filament_time", json!("30")),
            (
                "machine_start_gcode",
                json!("G28\nT0\nm1020 S1\nG1 X100 Y100 E10 F600\nm1020 S0\n"),
            ),
        ],
    );
}

#[test]
fn lower_m702_unload_before_t1_matches_native() {
    check_gcode(
        "lower-m702-c",
        TWO_FILAMENTS,
        &[
            ("single_extruder_multi_material", json!("1")),
            ("machine_load_filament_time", json!("20")),
            ("machine_unload_filament_time", json!("30")),
            (
                "machine_start_gcode",
                json!("G28\nT0\nG1 X50 Y50 E5 F600\nm702 C\nT1\nG1 X100 Y100 E5 F600\n"),
            ),
        ],
    );
}

#[test]
fn repetier_lower_m401_and_m402_matches_native() {
    check_gcode(
        "repetier-lower-m401-m402",
        ENDER3,
        &[
            ("gcode_flavor", json!("repetier")),
            (
                "machine_start_gcode",
                json!("G28\nG1 X20 Y20 F300\nm401\nG1 X180 Y20 F6000\nm402\nG1 X180 Y20 E1\n"),
            ),
        ],
    );
}

#[test]
fn lower_vg1_and_comment_vg1_matches_native() {
    check_gcode(
        "lower-vg1",
        ENDER3,
        &[(
            "machine_start_gcode",
            json!("G28\nG1 X10 Y10 F600\nvg1 X180 Y180 F300\n;vg1 X20 Y20 F300\n"),
        )],
    );
}

#[test]
fn lower_m140_bed_temp_warning_3mf_matches_native() {
    check_3mf(
        "lower-m140-3mf",
        ENDER3,
        &[
            ("machine_start_gcode", json!("G28\nm140 S95\n")),
            ("temperature_vitrification", json!(["80"])),
        ],
    );
}

#[test]
fn lower_m190_bed_temp_warning_3mf_matches_native() {
    check_3mf(
        "lower-m190-3mf",
        ENDER3,
        &[
            ("machine_start_gcode", json!("G28\nm190 S95\n")),
            ("temperature_vitrification", json!(["80"])),
        ],
    );
}

fn check_gcode(label: &str, fixture: &str, overrides: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(&fs::read(repo_root().join(fixture)).unwrap(), overrides);
    let root = runner.work_dir().join(label);
    let run = |bin: &Path, sub: &str| {
        let cwd = root.join(sub).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &project).unwrap();
        assert_eq!(
            invoke(
                bin,
                &cwd,
                &["--slice", "0", "--outputdir", "out", "input.3mf"]
            ),
            Some(0),
            "{label}: {} failed in {}",
            bin.display(),
            cwd.display()
        );
        let gcode = fs::read_dir(cwd.join("out"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "gcode"))
            .expect("sliced G-code output");
        normalize_header(&fs::read_to_string(gcode).unwrap())
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_lines_equal(label, &native, &ares);
}

fn check_3mf(label: &str, fixture: &str, overrides: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(&fs::read(repo_root().join(fixture)).unwrap(), overrides);
    let root = runner.work_dir().join(label);
    let export = |bin: &Path, sub: &str| {
        let cwd = root.join(sub).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &project).unwrap();
        assert_eq!(
            invoke(
                bin,
                &cwd,
                &["--slice", "1", "--export-3mf", "export.3mf", "input.3mf"],
            ),
            Some(0),
            "{label}: {} failed in {}",
            bin.display(),
            cwd.display()
        );
        let archive = cwd.join("export.3mf");
        (archive.clone(), comparator::read_members(&archive))
    };
    let (native_path, native) = export(runner.bin(), "native");
    let mut zip = ZipArchive::new(fs::File::open(&native_path).unwrap()).unwrap();
    let mut slice_info_text = String::new();
    zip.by_name("Metadata/slice_info.config")
        .unwrap()
        .read_to_string(&mut slice_info_text)
        .unwrap();
    assert!(
        slice_info_text.contains("1000C001"),
        "{label}: expected Native to emit 1000C001 bed-temp warning"
    );
    let (_, ares) = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}

fn patch_settings(archive_bytes: &[u8], overrides: &[(&str, Value)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(archive_bytes)).unwrap();
    let mut out = Cursor::new(Vec::with_capacity(archive_bytes.len()));
    let mut writer = ZipWriter::new(&mut out);
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            let map = settings.as_object_mut().unwrap();
            for (key, value) in overrides {
                map.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec_pretty(&settings).unwrap();
        }
        let options = SimpleFileOptions::default().compression_method(entry.compression());
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
    out.into_inner()
}

fn normalize_header(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.starts_with("; generated by OrcaSlicer ") {
                "; generated by OrcaSlicer <NORMALIZED>"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_lines_equal(label: &str, native: &str, ares: &str) {
    let native_lines: Vec<_> = native.lines().collect();
    let ares_lines: Vec<_> = ares.lines().collect();
    for (index, (expected, actual)) in native_lines.iter().zip(&ares_lines).enumerate() {
        assert_eq!(
            expected,
            actual,
            "{label}: first diff at line {} (native={} lines, ares={} lines)",
            index + 1,
            native_lines.len(),
            ares_lines.len()
        );
    }
    assert_eq!(
        native_lines.len(),
        ares_lines.len(),
        "{label}: line count mismatch"
    );
}
