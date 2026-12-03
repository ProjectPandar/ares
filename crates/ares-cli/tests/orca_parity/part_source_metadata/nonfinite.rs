use std::{fs, io::Cursor, io::Read, path::Path};

use zip::ZipArchive;

use super::{CANONICAL, OrcaRunner, ares_save, fixture_with_source, source_fields, stages};

const OFFSET_X: &str = "source_offset_x";

#[test]
fn round_trips_a_positive_infinite_part_source_offset() {
    compare(&["inf"], "inf");
}

#[test]
fn round_trips_a_negative_infinite_part_source_offset() {
    compare(&[" -INF"], "-inf");
}

#[test]
fn round_trips_a_nan_part_source_offset() {
    compare(&["nan"], "nan");
}

#[test]
fn round_trips_a_part_source_offset_that_overflows() {
    compare(&["1e999"], "inf");
}

#[test]
fn round_trips_a_part_source_offset_with_an_overflowing_prefix() {
    compare(&["1e999abc"], "inf");
}

#[test]
fn preserves_a_finite_part_source_offset() {
    compare(&["0.25"], "0.25");
}

#[test]
fn keeps_a_finite_part_source_offset_after_an_overflowing_entry() {
    compare(&["1e999abc", "0.25"], "0.25");
}

fn compare(offsets: &[&str], expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "nonfinite part source offsets require Native OrcaSlicer",
        );
        return;
    };
    let root = runner.work_dir();
    let fields = |wire: &[&str]| {
        let mut fields: Vec<_> = CANONICAL
            .iter()
            .copied()
            .filter(|&(key, _)| key != OFFSET_X)
            .collect();
        fields.extend(wire.iter().map(|&value| (OFFSET_X, value)));
        fixture_with_source(&fields)
    };
    let input = fields(offsets);
    let control = fixture_with_source(CANONICAL);
    let mut expected_fields: Vec<_> = CANONICAL
        .iter()
        .map(|&(key, value)| {
            (
                key.to_owned(),
                if key == OFFSET_X { expected } else { value }.to_owned(),
            )
        })
        .collect();
    expected_fields.sort_unstable();

    let native = root.join("native");
    let ares = root.join("ares");
    for work in [&native, &ares] {
        fs::create_dir(work).unwrap();
        fs::write(work.join("input.3mf"), &input).unwrap();
        fs::write(work.join("control.3mf"), &control).unwrap();
    }
    check_round_trip(&native, runner.bin(), &expected_fields, |input, output| {
        stages::run(
            runner.bin(),
            ["--arrange", "0", "--export-3mf", output, input].map(str::to_owned),
            stages::Stage::Export,
            &native,
        )
        .unwrap();
        fs::read(native.join(output)).unwrap()
    });
    check_round_trip(
        &ares,
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &expected_fields,
        |input, output| ares_save(fs::read(ares.join(input)).unwrap(), &ares.join(output)),
    );
}

fn check_round_trip(
    work: &Path,
    bin: &Path,
    expected: &[(String, String)],
    save: impl Fn(&str, &str) -> Vec<u8>,
) {
    for (input, output) in [("input.3mf", "saved.3mf"), ("saved.3mf", "resaved.3mf")] {
        assert_eq!(
            source_fields(&save(input, output)),
            expected,
            "{work:?}/{output}"
        );
    }
    let saved = slice(work, bin, "saved.3mf", "sliced.3mf");
    assert_eq!(source_fields(&saved), expected, "{work:?}/sliced.3mf");
    save("control.3mf", "control-saved.3mf");
    let control = slice(work, bin, "control-saved.3mf", "control-sliced.3mf");
    let saved = motion_commands(&saved);
    let control = motion_commands(&control);
    assert!(control.len() > 50, "expected sliced motion in {work:?}");
    assert!(
        saved == control,
        "source metadata changed sliced motion in {work:?}"
    );
}

fn slice(work: &Path, bin: &Path, input: &str, output: &str) -> Vec<u8> {
    stages::run(
        bin,
        ["--slice", "1", "--export-3mf", output, input].map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();
    fs::read(work.join(output)).unwrap()
}

pub(super) fn motion_commands(bytes: &[u8]) -> Vec<String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<_> = archive
        .file_names()
        .filter(|name| name.ends_with(".gcode"))
        .map(str::to_owned)
        .collect();
    let [name] = names.as_slice() else {
        panic!("expected one sliced G-code file");
    };
    let mut gcode = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut gcode)
        .unwrap();
    gcode
        .lines()
        .filter(|line| {
            line.split_once(' ')
                .is_some_and(|(command, _)| matches!(command, "G0" | "G1" | "G2" | "G3"))
        })
        .map(|line| line.split(';').next().unwrap().trim_end().to_owned())
        .collect()
}
