//! Slicedata cache export parity cases.
#![cfg(target_os = "linux")]

use crate::runner::OrcaRunner;

use super::cli_slicedata_load::{case_root, save_project, with_settings};
use super::cli_top_level_slice_actions::{
    Case, MK4, X1C, compare_case, compare_direct_case, compare_saved_case,
};

const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";
const TREE_SUPPORT_FIXTURE: &str = "tests/parity/mk4-tree-support-default-short-edge/default.3mf";
const NORMAL_SUPPORT_FIXTURE: &str = "tests/parity/support-continuity/floating-indep0.3mf";

type ExportCase = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);

#[test]
fn slicedata_export_bytes_match_native_on_default_profiles() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (profile, fixture) in [("mk4", MK4), ("x1c", X1C)] {
        for (mode, debug) in [("compact", "0"), ("tab", "4")] {
            let name = format!("export-slicedata-{profile}-{mode}");
            compare_case(
                &runner,
                &Case {
                    name: &name,
                    fixture,
                    args: &[
                        "--debug",
                        debug,
                        "--export-slicedata",
                        "out/cache",
                        "--slice",
                        "1",
                        "--outputdir",
                        "out",
                        "saved.3mf",
                    ],
                    ares_prefix: &[],
                    exit: 0,
                    stderr: false,
                    prepare: &["out/cache"],
                },
            );
        }
    }
}

#[test]
fn slicedata_export_support_layers_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases: [ExportCase; 6] = [
        (
            "normal-support-compact",
            NORMAL_SUPPORT_FIXTURE,
            &[],
            &["--debug", "0"],
        ),
        (
            "normal-support-tab",
            NORMAL_SUPPORT_FIXTURE,
            &[],
            &["--debug", "4"],
        ),
        (
            "tree-support-compact",
            TREE_SUPPORT_FIXTURE,
            &[("support_style", "tree_slim")],
            &["--debug", "0"],
        ),
        (
            "tree-support-tab",
            TREE_SUPPORT_FIXTURE,
            &[("support_style", "tree_slim")],
            &["--debug", "4"],
        ),
        (
            "tree-support-raft-compact",
            TREE_SUPPORT_FIXTURE,
            &[("support_style", "tree_slim"), ("raft_layers", "2")],
            &["--debug", "0"],
        ),
        (
            "normal-support-raft-compact",
            MK4,
            &[("raft_layers", "2")],
            &["--debug", "0"],
        ),
    ];
    for (name, fixture, edits, debug_args) in cases {
        let source_root = case_root(&format!("support-source-{name}"));
        let saved = save_project(&runner, &source_root, fixture);
        let saved = if edits.is_empty() {
            saved
        } else {
            with_settings(&saved, edits)
        };
        let mut args = Vec::from(debug_args);
        args.extend([
            "--export-slicedata",
            "out/cache",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ]);
        compare_saved_case(
            &runner,
            &Case {
                name,
                fixture,
                args: &args,
                ares_prefix: &[],
                exit: 0,
                stderr: false,
                prepare: &["out/cache"],
            },
            &saved,
        );
    }
}

#[test]
fn slicedata_export_all_plates_stops_at_failing_plate_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_case(
        &runner,
        &Case {
            name: "export-slicedata-all-plates-missing-root",
            fixture: TWO_PLATES,
            args: &[
                "--debug",
                "0",
                "--export-slicedata",
                "out/cache",
                "--slice",
                "0",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 203,
            stderr: true,
            prepare: &["out"],
        },
    );
}

#[path = "cli_action_order.rs"]
mod action_order;

#[path = "cli_action_combinations.rs"]
mod action_combinations;
#[path = "cli_transform_assemble.rs"]
mod transform_assemble;
#[path = "cli_transform_combinations.rs"]
mod transform_combinations;
#[path = "cli_transform_convert_unit.rs"]
mod transform_convert_unit;
#[path = "cli_transform_fixtures.rs"]
mod transform_fixtures;
#[path = "cli_transform_invalid_floats.rs"]
mod transform_invalid_floats;
#[path = "cli_transform_labels.rs"]
mod transform_labels;
