use std::{fs, io::Cursor, path::Path};

use zip::ZipArchive;

use super::super::{nonfinite::motion_commands, sliced_cli::sliced_export};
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
