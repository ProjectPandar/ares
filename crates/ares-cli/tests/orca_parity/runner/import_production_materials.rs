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

#[test]
fn production_components_match_native_slice_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_slice_parity(
        &runner,
        "3mf-import-production-components",
        &[
            ("control", "control"),
            (
                "nested-production-submodel",
                "nested-production-submodel-control",
            ),
            ("build-item-p-path", "build-item-p-path-control"),
            (
                "component-missing-referenced",
                "component-missing-referenced",
            ),
            (
                "unreferenced-missing-component",
                "unreferenced-missing-component",
            ),
            (
                "component-unauthorized-referenced",
                "component-unauthorized-referenced",
            ),
            (
                "component-unauthorized-unreferenced",
                "component-unauthorized-unreferenced",
            ),
            (
                "submodel-p-path-component-unauthorized",
                "submodel-p-path-component-unauthorized",
            ),
            (
                "submodel-p-path-component-authorized-different",
                "submodel-p-path-component-authorized-different",
            ),
            ("repeat", "submodel-p-path-component-authorized-different"),
        ],
    );
}

#[test]
fn relationship_admission_match_native_slice_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_slice_parity(
        &runner,
        "3mf-import-relationship-admission",
        &[
            ("control", "control"),
            ("duplicate-rel-id", "duplicate-rel-id"),
            ("orphan-model-rels", "orphan-model-rels"),
            ("rels-alternate-model-type", "rels-alternate-model-type"),
            ("package-rels-extra-submodel", "package-rels-extra-submodel"),
            ("submodel-rels-ignored", "submodel-rels-ignored"),
            ("repeat", "package-rels-extra-submodel"),
        ],
    );
}

#[test]
fn object_shape_validation_match_native_slice_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    run_slice_parity(
        &runner,
        "3mf-import-object-shape-validation",
        &[
            ("control", "control"),
            ("object-mesh-and-components", "object-mesh-and-components"),
            ("object-neither", "object-neither"),
            (
                "unreferenced-bad-triangle-index",
                "unreferenced-bad-triangle-index",
            ),
            ("repeat", "object-mesh-and-components"),
        ],
    );
}
