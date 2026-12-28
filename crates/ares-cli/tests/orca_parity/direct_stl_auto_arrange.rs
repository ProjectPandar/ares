#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{cli_no_check::run, direct_stl_slice::compare_slice};
use crate::{artifacts, runner::OrcaRunner};

#[path = "direct_stl_auto_arrange/align_to_y_axis.rs"]
mod align_to_y_axis;
#[path = "direct_stl_auto_arrange/all_routes.rs"]
mod all_routes;
#[path = "direct_stl_auto_arrange/arrange_modes.rs"]
mod arrange_modes;
#[path = "direct_stl_auto_arrange/circle_bed_area.rs"]
mod circle_bed_area;
#[path = "direct_stl_brim.rs"]
mod direct_stl_brim;
#[path = "direct_stl_ground_face.rs"]
mod direct_stl_ground_face;
#[path = "direct_stl_ground_transforms.rs"]
mod direct_stl_ground_transforms;
#[path = "direct_stl_orient.rs"]
mod direct_stl_orient;
#[path = "direct_stl_scale.rs"]
mod direct_stl_scale;
#[path = "direct_stl_auto_arrange/overflow_new_towers.rs"]
mod overflow_new_towers;
#[path = "direct_stl_auto_arrange/presets.rs"]
mod presets;
#[path = "direct_stl_auto_arrange/rectilinear_cube.rs"]
mod rectilinear_cube;
#[path = "direct_stl_auto_arrange/saved_align_to_y_axis.rs"]
mod saved_align_to_y_axis;
#[path = "direct_stl_auto_arrange/single_stl.rs"]
mod single_stl;
#[path = "direct_stl_auto_arrange/stock_labels.rs"]
mod stock_labels;

#[test]
fn cli_direct_stl_arranges_separate_inputs_by_default() {
    compare_slice("1", 2, None, false);
}

#[test]
fn cli_direct_stl_arranges_separate_inputs_when_forced() {
    compare_slice("0", 2, Some("1"), false);
}

#[test]
fn cli_direct_stl_slices_a_cube_with_stock_inherited_presets() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-stock-presets-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = crate::runner::repo_root();
    let mut argv = presets::SNAPMAKER.stock_args().to_vec();
    argv.extend(["--arrange", "1", "--slice", "0", "--outputdir", "out"].map(OsString::from));
    argv.push(repo.join("tests/parity/cube10.stl").into_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let native = super::cli_no_check::gcode(&root.join("native/cwd"));
    let ares = super::cli_no_check::gcode(&root.join("ares/cwd"));
    assert!(
        !native.is_empty() && ares == native,
        "G-code differs at {root:?}"
    );
}

fn slice_plate_one(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> Vec<u8> {
    let output = run(bin, root, engine, argv);
    let out = root.join(engine).join("cwd/out");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{engine} slice at {out:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{engine} result at {out:?}");
    assert_eq!(report["plate_index"], 1, "{engine} plate at {out:?}");
    fs::read(out.join("plate_1.gcode")).unwrap()
}
