use std::{fs, path::Path};

use super::super::cli_no_check::inventory;
use super::override_diagnostics::{argv, input_path, run_engine, work_root};
use crate::{
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const DOME: &str = "tests/parity/object-layer-profiles/tree-support-dome.3mf";

fn verify_parity(model: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let input = input_path(model);
    let argv = argv(&input, options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv, false);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        false,
    );
    assert!(!native.status.success(), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
}

fn verify_slice_parity(model: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root();
    let input = input_path(model);
    let argv = argv(&input, options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run_engine(runner.bin(), &root, "native", &argv, true);
    let ares = run_engine(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        true,
    );
    assert!(native.status.success(), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );
    compare_output_dir(
        &root.join("native/cwd/out"),
        &root.join("ares/cwd/out"),
        &root,
    );
}

fn compare_output_dir(native: &Path, ares: &Path, root: &Path) {
    let mut names = fs::read_dir(native)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    names.sort();
    let mut actual = fs::read_dir(ares)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    actual.sort();
    assert_eq!(actual, names, "{root:?}");
    let mut gcodes = 0;
    for name in names {
        let native_path = native.join(&name);
        let ares_path = ares.join(&name);
        if name == "result.json" {
            let native_bytes = fs::read(&native_path).unwrap();
            let ares_bytes = fs::read(&ares_path).unwrap();
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "result.json: {root:?}"
            );
        } else if name.to_string_lossy().ends_with(".gcode") {
            let native_bytes = fs::read(&native_path).unwrap();
            let ares_bytes = fs::read(&ares_path).unwrap();
            compare_ordered_bytes_generator_only(&native_bytes, &ares_bytes)
                .unwrap_or_else(|error| panic!("{root:?}: {error}"));
            gcodes += 1;
        }
    }
    assert!(gcodes > 0, "{root:?}");
}

#[test]
fn width_bound_overrides_win_over_range_at_cli_validation() {
    for (model, options) in [
        (X1C, &["--outer-wall-line-width", "1000"][..]),
        (X1C, &["--outer-wall-line-width", "1000.1"][..]),
        (MK4, &["--bridge-line-width", "100"][..]),
        (MK4, &["--bridge-line-width", "100.1"][..]),
        (MK4, &["--bridge-line-width", "100.1%"][..]),
        (MK4, &["--nozzle-diameter", "1,2"][..]),
        (MK4, &["--nozzle-diameter", "1,2,3"][..]),
    ] {
        verify_parity(model, options);
    }
}

#[test]
fn basic_domain_overrides_report_invalid_value_before_range() {
    for (model, options) in [
        (X1C, &["--bottom-shell-layers", "-1"][..]),
        (X1C, &["--top-shell-layers", "-1"][..]),
        (X1C, &["--wall-loops", "-1"][..]),
    ] {
        verify_parity(model, options);
    }
}

#[test]
fn invalid_nozzle_diameters_report_validation_map_like_native() {
    for value in ["0", "-1", ""] {
        verify_parity(MK4, &["--nozzle-diameter", value]);
    }
}

#[test]
fn bridge_width_percent_pairwise_rows_match_native() {
    for angle in ["0", "45", "90"] {
        verify_parity(
            DOME,
            &[
                "--enable-support=0",
                "--bridge-angle",
                angle,
                "--bridge-line-width",
                "120%",
            ],
        );
    }
}

#[test]
fn full_config_range_loop_skips_non_member_ironing_expansion() {
    for value in ["-100.1", "100.1"] {
        verify_slice_parity(MK4, &["--ironing-expansion", value]);
    }
}

#[test]
fn legacy_extruder_override_reports_spread_filament_ids_after_legacy_expansion() {
    verify_parity(X1C, &["--extruder", "-1"]);
}
