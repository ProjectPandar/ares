//! 3MF import compatibility fixtures exercising upstream loader tolerance.
use super::{OrcaRunner, import_slice_parity::run_slice_parity};

#[test]
fn unknown_elements_match_native_slice_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_slice_parity(
        &runner,
        "3mf-import-unknown-elements",
        &[
            ("control", "control"),
            ("positive", "positive"),
            ("repeat", "positive"),
        ],
    );
}

#[test]
fn required_extensions_match_native_slice_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_slice_parity(
        &runner,
        "3mf-import-required-extensions",
        &[
            ("control", "control"),
            ("positive", "positive"),
            ("positive-only", "positive-only"),
            ("repeat", "positive"),
        ],
    );
}
