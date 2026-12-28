use std::fs;
use std::path::PathBuf;

use super::saved_project_helpers::{Case, run_pair, runner};
use crate::golden;
use crate::native_wall_clock::result_comparison_bytes;

const CROSSING_GAPS: &[u8] =
    include_bytes!("../../../../../tests/parity/mesh-edge-pairing/crossing-gaps.3mf");
const DISTRIBUTE_THREE: &[u8] =
    include_bytes!("../../../../../tests/parity/planar-cut/distribute-three-objects.3mf");

fn case(extra: &'static [&'static str], plural: bool) -> Case {
    Case {
        with_presets: false,
        extra,
        plural,
        slice_route: false,
    }
}

#[test]
fn cli_export_stl_saved_i3_align_off_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_stl_case(
        &runner,
        "saved-i3-align-off-stl",
        CROSSING_GAPS,
        &case(&["--arrange", "1", "--align-to-y-axis=0"], false),
        &[
            "out/result.json",
            "out/stl/obj_1_cube10.stl",
            "out/stl/obj_2_other-cube.stl",
        ],
    );
}

#[test]
fn cli_export_stls_saved_corexy_align_on_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    compare_stl_case(
        &runner,
        "saved-corexy-align-on-stls",
        DISTRIBUTE_THREE,
        &case(&["--arrange", "1", "--align-to-y-axis=1"], true),
        &[
            "out/plurals/obj_1_cut-prism.stl",
            "out/plurals/obj_2_cut-prism.stl",
            "out/plurals/obj_3_cut-prism.stl",
            "out/result.json",
        ],
    );
}

#[test]
fn cli_slice_export_stl_saved_corexy_align_on_matches_native() {
    let Some(runner) = runner() else {
        return;
    };
    let (native, ares) = run_pair(
        &runner,
        "saved-corexy-align-on-slice-stl",
        DISTRIBUTE_THREE,
        &case(
            &["--arrange", "1", "--align-to-y-axis=1", "--slice", "1"],
            false,
        ),
    );
    assert_eq!(
        native.code,
        Some(0),
        "native: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.code,
        native.code,
        "ares: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(native.stderr, b"");
    assert_eq!(ares.stderr, native.stderr);
    let expected: Vec<PathBuf> = [
        "out/plate_1.gcode",
        "out/result.json",
        "out/stl/obj_1_cut-prism.stl",
        "out/stl/obj_2_cut-prism.stl",
        "out/stl/obj_3_cut-prism.stl",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(native.files, expected, "native inventory");
    assert_eq!(ares.files, expected, "ares inventory");
    assert_eq!(
        result_comparison_bytes(&fs::read(native.dir.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares.dir.join("out/result.json")).unwrap()),
        "result.json"
    );
    let native_gcode = fs::read(native.dir.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares.dir.join("out/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|difference| panic!("plate_1.gcode: {difference}"));
    for path in &expected[2..] {
        assert_eq!(
            fs::read(ares.dir.join(path)).unwrap(),
            fs::read(native.dir.join(path)).unwrap(),
            "{path:?}"
        );
    }
}

fn compare_stl_case(
    runner: &crate::OrcaRunner,
    label: &str,
    input: &[u8],
    case: &Case,
    expected: &[&str],
) {
    let (native, ares) = run_pair(runner, label, input, case);
    assert_eq!(
        native.code,
        Some(0),
        "{label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.code,
        native.code,
        "{label}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(native.stderr, b"", "{label}");
    assert_eq!(ares.stderr, native.stderr, "{label}");
    let expected: Vec<PathBuf> = expected.iter().map(PathBuf::from).collect();
    assert_eq!(native.files, expected, "{label} native inventory");
    assert_eq!(ares.files, expected, "{label} ares inventory");
    assert_eq!(
        result_comparison_bytes(&fs::read(native.dir.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares.dir.join("out/result.json")).unwrap()),
        "{label} result.json"
    );
    for path in &expected {
        if path.ends_with("result.json") {
            continue;
        }
        assert_eq!(
            fs::read(ares.dir.join(path)).unwrap(),
            fs::read(native.dir.join(path)).unwrap(),
            "{label} {path:?}"
        );
    }
}
