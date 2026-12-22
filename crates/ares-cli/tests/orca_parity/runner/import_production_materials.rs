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

#[test]
fn attribute_defaults_match_native_slice_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_slice_parity(
        &runner,
        "3mf-import-attribute-defaults",
        &[
            ("control", "control"),
            ("metadata-no-name", "metadata-no-name"),
            (
                "metadata-after-named-missing",
                "metadata-after-named-missing",
            ),
            ("metadata-name-empty", "metadata-name-empty"),
            ("colorgroup-no-id", "colorgroup-no-id"),
            ("colorgroup-no-color-attr", "colorgroup-no-color-attr"),
            ("object-id-missing", "object-id-missing"),
            ("object-type-empty", "object-type-empty"),
            ("colorgroup-pid-extruder2", "colorgroup-pid-extruder2"),
            ("triangle-pid-material-attrs", "triangle-pid-material-attrs"),
            ("repeat", "triangle-pid-material-attrs"),
        ],
    );
}
