use std::{fs, path::Path};

use super::{CANONICAL, Fields, OrcaRunner, fixture_with_source, source_fields, stages};

#[test]
fn exports_last_occurrences_of_part_source_metadata() {
    let duplicate = [
        ("source_file", "private/Final.stl"),
        ("source_object_id", "7"),
        ("source_volume_id", "8"),
        ("source_offset_x", "0.75"),
    ];
    let expected = [
        ("source_file", "Final.stl"),
        ("source_object_id", "7"),
        ("source_volume_id", "8"),
        ("source_offset_x", "0.75"),
        ("source_offset_y", "-0.5"),
        ("source_offset_z", "0"),
    ];
    compare_sliced(&[CANONICAL, &duplicate].concat(), &expected);
}

#[test]
fn exports_a_part_source_id_with_a_decimal_prefix() {
    let mut input = CANONICAL.to_vec();
    input[1].1 = " +02suffix";
    compare_sliced(&input, CANONICAL);
}

#[test]
fn exports_a_part_source_offset_with_a_decimal_prefix() {
    let mut input = CANONICAL.to_vec();
    input[3].1 = " -0.25mm";
    let mut expected = CANONICAL.to_vec();
    expected[3].1 = "-0.25";
    compare_sliced(&input, &expected);
}

fn compare_sliced(input: Fields<'_>, expected: Fields<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "sliced part source metadata requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let input = fixture_with_source(input);
    fs::write(work.join("input.3mf"), &input).unwrap();
    let mut expected: Vec<_> = expected
        .iter()
        .map(|&(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    expected.sort_unstable();

    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(
        source_fields(&native),
        expected,
        "Native sliced export in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    assert_eq!(
        source_fields(&ares),
        expected,
        "Ares sliced export in {work:?}"
    );
}

pub(super) fn sliced_export(bin: &Path, work: &Path) -> Vec<u8> {
    fs::create_dir(work).unwrap();
    stages::run(
        bin,
        ["--slice", "1", "--export-3mf", "sliced.3mf", "../input.3mf"].map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();
    fs::read(work.join("sliced.3mf")).unwrap()
}
