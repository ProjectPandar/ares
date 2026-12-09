use std::{fs, io::Cursor, path::Path};

use zip::ZipArchive;

use super::super::super::export_3mf_sliced_rejection::rewrite_project;
use super::super::{
    ModelSettings, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export,
};
use super::{
    CENTERED, OrcaRunner, SHIFTED, STOCK, decode_world_mesh, expected_fields, offset_fixture,
    source_fields,
};

#[test]
fn fills_omitted_source_axes_from_the_stock_mesh() {
    compare(STOCK, [None; 3], ["0", "0", "3"]);
}

#[test]
fn fills_omitted_source_axes_from_the_shifted_mesh() {
    compare(SHIFTED, [None; 3], ["4", "-2", "4"]);
}

#[test]
fn fills_only_the_omitted_source_axis() {
    compare(SHIFTED, [Some("0"), Some("0.5"), None], ["0", "0.5", "4"]);
}

#[test]
fn retains_complete_source_offsets_on_the_stock_mesh() {
    compare(STOCK, [Some("0"), Some("0"), Some("3")], ["0", "0", "3"]);
}

#[test]
fn retains_complete_source_offsets_on_the_shifted_mesh() {
    compare(
        SHIFTED,
        [Some("4"), Some("-2"), Some("4")],
        ["4", "-2", "4"],
    );
}

#[test]
fn retains_complete_source_offsets_distinct_from_the_local_center() {
    compare(
        SHIFTED,
        [Some("0"), Some("0.5"), Some("4")],
        ["0", "0.5", "4"],
    );
}

#[test]
fn retains_explicit_zero_source_offsets_on_the_shifted_mesh() {
    compare(SHIFTED, [Some("0"); 3], ["0"; 3]);
}

#[test]
fn fills_omitted_source_axes_with_zero_for_a_centered_mesh() {
    compare(CENTERED, [None; 3], ["0"; 3]);
}

#[test]
fn fills_all_omitted_axes_when_source_filename_is_absent() {
    compare_fallback([None; 6], ["input.3mf", "0", "0", "4", "-2", "4"]);
}

#[test]
fn fills_only_omitted_axes_when_source_filename_is_empty() {
    compare_fallback(
        [
            Some(""),
            Some("-1"),
            Some("8"),
            None,
            Some("0"),
            Some("8.5"),
        ],
        ["input.3mf", "0", "8", "4", "0", "8.5"],
    );
}

fn compare_fallback(input_fields: [Option<&str>; 6], expected: [&str; 6]) {
    const SOLE: &[u8] =
        include_bytes!("../../../../../../tests/parity/sliced-shared-mesh/sole-owner.3mf");
    const KEYS: [&str; 6] = [
        "source_file",
        "source_object_id",
        "source_volume_id",
        "source_offset_x",
        "source_offset_y",
        "source_offset_z",
    ];
    let input = rewrite_project(SOLE, |name, xml| {
        if name != SETTINGS {
            return xml.to_owned();
        }
        let old = ["Part-1.stl", "3", "8", "4", "0", "4"];
        KEYS.into_iter().zip(old).zip(input_fields).fold(
            xml.to_owned(),
            |xml, ((key, old), new)| {
                let marker = format!(r#"<metadata key="{key}" value="{old}" />"#);
                assert_eq!(xml.matches(&marker).count(), 1);
                let replacement = new.map_or_else(String::new, |value| {
                    format!(r#"<metadata key="{key}" value="{value}" />"#)
                });
                xml.replacen(&marker, &replacement, 1)
            },
        )
    });
    let fields = |values: [Option<&str>; 6]| {
        let mut fields: Vec<_> = KEYS
            .into_iter()
            .zip(values)
            .filter_map(|(key, value)| Some((key.to_owned(), value?.to_owned())))
            .collect();
        fields.sort_unstable();
        fields
    };
    assert_eq!(source_fields(&input), fields(input_fields));
    compare_fallback_exports(&input, fields(expected.map(Some)));
}

fn compare_fallback_exports(input: &[u8], fields: Vec<(String, String)>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "sliced implicit source offsets require Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let world = super::world_mesh(input);
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(
        source_fields(&native),
        fields,
        "Native source fields in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    for output in [native.as_slice(), ares.as_slice()] {
        let zip = ZipArchive::new(Cursor::new(output)).unwrap();
        assert_eq!(decode_world_mesh(zip), world, "sliced geometry in {work:?}");
    }
    let motion = motion_commands(&native);
    assert!(
        motion.len() > 50,
        "expected Native sliced motion in {work:?}"
    );
    assert!(
        motion_commands(&ares) == motion,
        "sliced motion differs in {work:?}"
    );
    assert_eq!(saved_part_matrix(&ares), saved_part_matrix(&native));
    assert_eq!(
        source_fields(&ares),
        fields,
        "Ares sliced source fields in {work:?}"
    );
}

fn compare(shift: [i32; 3], offsets: [Option<&str>; 3], expected: [&str; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "sliced implicit source offsets require Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let (input, world) = offset_fixture(shift, offsets);
    fs::write(work.join("input.3mf"), input).unwrap();
    let fields = expected_fields(expected);
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(
        source_fields(&native),
        fields,
        "Native source fields in {work:?}"
    );
    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    for output in [native.as_slice(), ares.as_slice()] {
        let zip = ZipArchive::new(Cursor::new(output)).unwrap();
        assert_eq!(decode_world_mesh(zip), world, "sliced geometry in {work:?}");
    }
    let motion = motion_commands(&native);
    assert!(
        motion.len() > 50,
        "expected Native sliced motion in {work:?}"
    );
    assert!(
        motion_commands(&ares) == motion,
        "sliced motion differs in {work:?}"
    );
    assert_eq!(
        source_fields(&ares),
        fields,
        "Ares sliced source fields in {work:?}"
    );
}

fn saved_part_matrix(bytes: &[u8]) -> Vec<f64> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let reader = std::io::BufReader::new(zip.by_name(SETTINGS).unwrap());
    let config: ModelSettings = quick_xml::de::from_reader(reader).unwrap();
    let [object] = config.objects.as_slice() else {
        panic!("expected one object")
    };
    let [part] = object.parts.as_slice() else {
        panic!("expected one part")
    };
    let matrix = part
        .metadata
        .iter()
        .find(|entry| entry.key == "matrix")
        .unwrap();
    let values: Vec<_> = matrix
        .value
        .split_ascii_whitespace()
        .map(|value| value.parse().unwrap())
        .collect();
    assert_eq!(values.len(), 16);
    values
}
