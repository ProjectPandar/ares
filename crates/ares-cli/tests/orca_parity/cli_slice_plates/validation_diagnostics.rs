use std::{fs, path::Path};

use super::super::cli_no_check::inventory;
use super::override_diagnostics::{argv, input_path, run_engine, work_root};
use crate::runner::OrcaRunner;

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
