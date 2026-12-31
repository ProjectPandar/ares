#![cfg(unix)]
//! Empty printable areas arrange like Native's undefined zero box instead of panicking.

use serde_json::{Value, json};

use super::todo649_support::{PRESET_TEMPLATE, run_both, runner, write_presets};

#[test]
fn empty_printable_area_stl_slices_like_native() {
    let Some(runner) = runner() else {
        return;
    };
    for (label, area) in [
        ("empty-bed-empty", json!([])),
        ("empty-bed-nested-empty", json!([[]])),
    ] {
        let case = run_both(
            label,
            &runner,
            |root| {
                write_presets(root, |machine: &mut Value, _, _| {
                    machine["printable_area"] = area.clone();
                });
            },
            PRESET_TEMPLATE,
        );
        assert_eq!(case.native_code, Some(0), "{label}");
    }
}
