use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use ares_core::{ConfigOverrides, PlaterSession};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, runner::stages};

const FIXTURE: &[u8] = include_bytes!("../../../../tests/parity/imex-plate-routing/plate-copy.3mf");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const CANONICAL: &str = "key=\"imex_parallel_mode\"";
const LEGACY: &str = "key=\"ixex_parallel_mode\"";

#[test]
fn migrates_the_legacy_plate_imex_mode_key_on_save() {
    compare_round_trip(legacy_fixture());
}

#[test]
fn preserves_the_canonical_plate_imex_mode_key_on_save() {
    compare_round_trip(FIXTURE.to_vec());
}

fn compare_round_trip(input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate IMEX mode migration requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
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

    let expected_modes = ["SET_PRINT_MODE MODE=COPY"];
    for original in [&native_original, &ares_original] {
        assert_eq!(startup_modes(original), expected_modes, "{work:?}");
    }
    let expected = (
        (vec!["copy".to_owned()], Vec::new()),
        expected_modes.to_vec(),
    );
    assert_eq!(
        (plate_modes(&native), startup_modes(&native_reopened)),
        expected,
        "Native round trip in {work:?}"
    );
    assert_eq!(
        (plate_modes(&saved), startup_modes(&ares_reopened)),
        expected,
        "Ares round trip in {work:?}"
    );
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

fn startup_modes(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|line| line.starts_with("SET_PRINT_MODE "))
        .collect()
}

fn plate_modes(input: &[u8]) -> (Vec<String>, Vec<String>) {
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
    let values = |key| {
        plate
            .split('<')
            .filter_map(|element| element.strip_prefix("metadata "))
            .filter_map(|attributes| attributes.strip_prefix(key))
            .map(|rest| {
                rest.strip_prefix(" value=\"")
                    .unwrap()
                    .split_once('"')
                    .unwrap()
                    .0
                    .to_owned()
            })
            .collect()
    };
    (values(CANONICAL), values(LEGACY))
}

fn legacy_fixture() -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        if member.name() != MODEL_SETTINGS {
            writer.raw_copy_file(member).unwrap();
            continue;
        }
        let mut xml = String::new();
        member.read_to_string(&mut xml).unwrap();
        assert_eq!(xml.matches(CANONICAL).count(), 1);
        assert!(!xml.contains(LEGACY));
        writer
            .start_file(MODEL_SETTINGS, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(xml.replace(CANONICAL, LEGACY).as_bytes())
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}
