use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use ares_core::{ConfigOverrides, PlaterSession};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, runner::stages};

#[path = "plate_spiral_mode/raft_surface_type.rs"]
mod raft_surface_type;
#[path = "plate_spiral_vase_saved.rs"]
mod saved;

const FIXTURE: &[u8] = include_bytes!("../../../../tests/parity/seam-paint-spiral/k1-plain.3mf");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";
const MODE_KEY: &str = "<metadata key=\"spiral_mode\" value=\"";

#[test]
fn keeps_spiral_mode_enabled_when_a_saved_plate_is_reopened() {
    compare_round_trip(Some("true"));
}

#[test]
fn preserves_an_explicitly_disabled_spiral_mode_on_a_saved_plate() {
    compare_round_trip(Some("false"));
}

#[test]
fn leaves_spiral_mode_absent_when_the_plate_inherits_the_project() {
    compare_round_trip(None);
}

#[test]
fn reads_plate_spiral_mode_with_native_boolalpha_rules() {
    for mode in ["1", "0", "2", "True", "TRUE", "yes", "", " true"] {
        compare_round_trip(Some(mode));
    }
}

#[test]
fn writes_plate_spiral_mode_on_export_and_slice_export_like_native() {
    for mode in ["true", "false", "1"] {
        for slice in [false, true] {
            compare_exported_model_settings(mode, slice);
        }
    }
}

fn compare_exported_model_settings(mode: &str, slice: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate spiral mode export requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(format!("export-{mode}-{slice}"));
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("input.3mf"), fixture_with_plate_mode(Some(mode))).unwrap();
    let argv: &[&str] = if slice {
        &["--slice", "1", "--export-3mf", "out.3mf", "input.3mf"]
    } else {
        &["--export-3mf", "out.3mf", "input.3mf"]
    };
    let export = |bin: &Path, engine: &str| {
        let cwd = work.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(work.join("input.3mf"), cwd.join("input.3mf")).unwrap();
        assert_eq!(
            super::export_3mf_sliced::invoke(bin, &cwd, argv),
            Some(0),
            "{engine} export {mode} slice={slice} in {work:?}"
        );
        let mut archive =
            ZipArchive::new(Cursor::new(fs::read(cwd.join("out.3mf")).unwrap())).unwrap();
        let mut xml = String::new();
        archive
            .by_name(MODEL_SETTINGS)
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(
        ares, native,
        "model_settings.config {mode} slice={slice} in {work:?}"
    );
    let expected = if mode.trim_start().starts_with("true") {
        "true"
    } else {
        "false"
    };
    assert!(
        ares.contains(&format!(
            "<metadata key=\"spiral_mode\" value=\"{expected}\"/>"
        )),
        "missing spiral_mode={expected} for {mode} slice={slice} in {work:?}"
    );
}

fn compare_round_trip(mode: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "plate spiral mode save and reopen requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let input = fixture_with_plate_mode(mode);
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ["--arrange", "0", "--export-3mf", "native.3mf", "input.3mf"].map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();
    let native = fs::read(work.join("native.3mf")).unwrap();
    let session = PlaterSession::load(input).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(work.join("ares.3mf"), &saved).unwrap();

    let native_original = native_slice(&runner, "input.3mf", "native-original");
    let native_reopened = native_slice(&runner, "native.3mf", "native-reopened");
    let ares_original = ares_slice(work, "input.3mf", "ares-original");
    let ares_reopened = ares_slice(work, "ares.3mf", "ares-reopened");

    let enabled = mode.is_some_and(|value| value.trim_start().starts_with("true"));
    let expected = mode
        .map(|_| if enabled { "true" } else { "false" }.to_owned())
        .into_iter()
        .collect::<Vec<_>>();
    assert_eq!(plate_mode(&native), expected, "Native archive in {work:?}");
    check_slice(&native_original, enabled);
    check_slice(&native_reopened, enabled);
    check_slice(&ares_original, enabled);
    assert_eq!(plate_mode(&saved), expected, "Ares archive in {work:?}");
    check_slice(&ares_reopened, enabled);
}

fn native_slice(runner: &OrcaRunner, input: &str, output: &str) -> String {
    let work = runner.work_dir();
    fs::create_dir(work.join(output)).unwrap();
    stages::run(
        runner.bin(),
        ["--slice", "0", "--outputdir", output, input].map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap();
    fs::read_to_string(work.join(output).join("plate_1.gcode")).unwrap()
}

fn ares_slice(work: &Path, input: &str, output: &str) -> String {
    fs::create_dir(work.join(output)).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(work)
        .args(["--slice", "0", "--outputdir", output, input])
        .output()
        .unwrap();
    fs::write(work.join(output).join("stderr"), &result.stderr).unwrap();
    assert!(result.status.success(), "{work:?}/{output}: {result:?}");
    fs::read_to_string(work.join(output).join("plate_1.gcode")).unwrap()
}

fn check_slice(gcode: &str, enabled: bool) {
    let values: Vec<_> = gcode
        .lines()
        .filter_map(|line| line.strip_prefix("; spiral_mode = "))
        .collect();
    assert_eq!(values, [if enabled { "1" } else { "0" }]);
    let rising = gcode
        .lines()
        .filter(|line| {
            let command = line.split(';').next().unwrap();
            let mut words = command.split_ascii_whitespace();
            if words.next() != Some("G1") {
                return false;
            }
            let has = |axis| words.clone().any(|word| word.starts_with(axis));
            (has('X') || has('Y')) && has('Z') && has('E')
        })
        .count();
    assert_eq!(rising, if enabled { 135 } else { 0 });
}

fn plate_mode(input: &[u8]) -> Vec<String> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(MODEL_SETTINGS)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert_eq!(xml.matches("<plate>").count(), 1);
    let plate = xml
        .split_once("<plate>")
        .unwrap()
        .1
        .split_once("</plate>")
        .unwrap()
        .0;
    plate
        .match_indices(MODE_KEY)
        .map(|(index, key)| {
            plate[index + key.len()..]
                .split_once('"')
                .unwrap()
                .0
                .to_owned()
        })
        .collect()
}

fn fixture_with_plate_mode(mode: Option<&str>) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == PROJECT_SETTINGS {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(settings["spiral_mode"], "1");
            settings["spiral_mode"] = json!("0");
            bytes = serde_json::to_vec(&settings).unwrap();
        } else if member.name() == MODEL_SETTINGS
            && let Some(mode) = mode
        {
            let xml = String::from_utf8(bytes).unwrap();
            assert_eq!(xml.matches("<plate>").count(), 1);
            assert!(!xml.contains(MODE_KEY));
            bytes = xml
                .replace("<plate>", &format!("<plate>{MODE_KEY}{mode}\"/>"))
                .into_bytes();
        }
        writer
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
