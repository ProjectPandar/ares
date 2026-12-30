//! `Point.hpp:515-620` (`ClosestPointInRadiusLookup::find`) and
//! `TriangleMeshSlicer.cpp:1409-1510`: gap-closing ties follow libstdc++
//! `unordered_multimap::equal_range` order.

use std::{collections::BTreeSet, fs, process::Command};

use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    runner::native_api_cli::{NativeCase, sha},
};

const EARS: &[u8] =
    include_bytes!("../../../../tests/parity/validation/brim_support_and_painted_ears/ears.3mf");
const EARS_SHA: &str = "e940f42d061f2d4b920b1e34407b91e862b8bd6a4b332d89586652b7e508f5e5";
const EARS_X1C: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/brim_support_and_painted_ears/ears-x1c.3mf"
);
const EARS_X1C_SHA: &str = "90e24c0412bd587853dbe65fc45cde797032b9aea1459cd3f9be075acfb1607f";

#[test]
fn ears_orient_gap_closing_tie_matches_native() {
    compare("ears", EARS, EARS_SHA);
}

#[test]
fn bambu_x1c_orient_gap_closing_tie_matches_native() {
    compare("ears-x1c", EARS_X1C, EARS_X1C_SHA);
}

fn compare(label: &str, project: &[u8], expected_sha: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(project), expected_sha);
    let options = ["--orient", "1"];
    let case = NativeCase::slice_live_with_args(
        &runner,
        project,
        &format!("gap-closing-tie-{label}-"),
        &options,
    );
    let widths = gap_fill_widths(&case.native);
    assert!(
        widths.len() >= 2,
        "{label}: gap fill must use several widths: {widths:?}; {:?}",
        case.root
    );
    let output_dir = case.root.join("ares-out");
    fs::create_dir(&output_dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&output_dir)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &output.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "{label}: {output:?}; {:?}",
        case.root
    );
    compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output_dir.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn gap_fill_widths(gcode: &str) -> BTreeSet<&str> {
    let mut in_gap = false;
    let mut widths = BTreeSet::new();
    for line in gcode.lines() {
        if let Some(kind) = line
            .strip_prefix(";TYPE:")
            .or_else(|| line.strip_prefix("; FEATURE: "))
        {
            in_gap = kind == "Gap infill";
        } else if in_gap
            && let Some(width) = line
                .strip_prefix(";WIDTH:")
                .or_else(|| line.strip_prefix("; LINE_WIDTH: "))
        {
            widths.insert(width);
        }
    }
    widths
}
