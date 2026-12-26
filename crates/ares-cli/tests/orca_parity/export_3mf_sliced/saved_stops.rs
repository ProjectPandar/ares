#[path = "outside_plate.rs"]
mod outside_plate;

use std::{ffi::OsString, path::Path};

use crate::{
    case_support::cli_no_check::{inventory, run},
    runner::{OrcaRunner, repo_root},
};

const CROSSING: &str = "mesh-edge-pairing/crossing-gaps.3mf";
const GAP: &str = "mesh-edge-pairing/odd-reverse.3mf";
const RELATIVE: &str = "arachne/hole.stl";
const TEMPLATE: &str = "bbl-type1-tower/support-caps-change-filament-extruder-tower-off.3mf";

macro_rules! case {
    ($name:ident, $source:expr, $exit:literal $(, $flag:literal)*) => {
        #[test]
        fn $name() {
            verify(stringify!($name), $source, $exit, &[$($flag),*]);
        }
    };
}

case!(
    empty_import,
    "three-mf-geometry-import/bambu-boundary-absent.3mf",
    250
);
case!(
    empty_first_plate,
    "validation/print-bed-two-plates.3mf",
    250
);
case!(outside_plate, "arrange-hull/duplicate-minimal.3mf", 206);
case!(
    missing_nozzle_maps,
    "bbl-type1-tower/h2c-0.8-same-head.3mf",
    254
);
case!(relative_extrusion, RELATIVE, 205);
case!(missing_span, "imex-plate-routing/missing-span.3mf", 205);
case!(
    spiral_sequence,
    "spiral-vase-admission/two-object-by-layer.3mf",
    205
);
case!(
    sequential_collision,
    "validation/sequential-clearance/close.3mf",
    193
);
case!(
    temperature_range,
    "validation/allow-mix-temp/invalid-range.3mf",
    194
);
case!(
    empty_first_layers,
    "planar-cut/printable-auto-drop-floating-two.3mf",
    156
);
case!(
    manual_grouping,
    "h2c-manual-hybrid/unavailable-left.3mf",
    156
);
case!(
    tower_clearance,
    "type1-generated-footprint/auto-near-south.3mf",
    156
);
case!(conflict_precedes_warning, CROSSING, 155);
case!(empty_layers, GAP, 156);
case!(rotated_gap, "mesh-edge-pairing/odd-rotated.3mf", 156);
case!(
    cantilever_gap,
    "ordered-slicing-warnings/cantilever-with-gap.3mf",
    156
);
case!(custom_gcode, TEMPLATE, 156);
case!(
    warning_before_custom_gcode,
    "validation/cli-exit/custom-gcode/mk4-interpolate-table-range.3mf",
    156
);
case!(strict_first_warning, GAP, 156, "--strict");
case!(no_check_crossing, CROSSING, 0, "--no-check");
case!(no_check_gap, GAP, 0, "--no-check");
case!(outputdir_conflict, CROSSING, 155, "--outputdir", "out");
case!(outputdir_empty_layers, GAP, 156, "--outputdir", "out");
case!(outputdir_validation, RELATIVE, 205, "--outputdir", "out");
case!(outputdir_custom_gcode, TEMPLATE, 156, "--outputdir", "out");
case!(
    outputdir_success,
    "adaptive-cubic-bodies/k1-adaptive.3mf",
    0,
    "--outputdir",
    "out"
);

fn verify(name: &str, source: &str, exit: i32, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("saved-stop-{name}"));
    let input = repo_root().join("tests/parity").join(source);
    let save = run(
        runner.bin(),
        &root,
        "resave",
        &["--export-3mf".into(), "saved.3mf".into(), input.into()],
    );
    assert!(save.status.success(), "{root:?} {save:?}");
    let mut args: Vec<OsString> = flags.iter().map(OsString::from).collect();
    args.extend(["--slice", "1", "--export-3mf", "out.3mf"].map(OsString::from));
    args.push(root.join("resave/cwd/saved.3mf").into());
    let native = run(runner.bin(), &root, "native", &args);
    assert_eq!(native.status.code(), Some(exit), "{root:?} {native:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let products = |dir: &Path| {
        let mut files = inventory(dir);
        files.retain(|path| path != "00000.log");
        files
    };
    assert_eq!(products(&ares), products(&native), "{root:?}");
    let outputdir = flags.contains(&"--outputdir");
    super::saved_routes::compare_report(&native, &ares, outputdir);
    if exit == 0 && outputdir {
        super::compare_sliced_archives(&native.join("out/out.3mf"), &ares.join("out/out.3mf"));
    }
}
