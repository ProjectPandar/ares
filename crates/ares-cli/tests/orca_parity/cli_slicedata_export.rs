//! Slicedata cache export parity cases.
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use crate::runner::{OrcaRunner, repo_root};

use super::cli_slicedata_load::{
    case_root, normalized, repaired, run_bin, save_project, with_settings,
};
use super::cli_top_level_slice_actions::{
    Case, MK4, X1C, compare_case, compare_direct_case, compare_saved_case,
};

const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";
const TWO_OBJECT_MULTI_EXTRUDER: &str = "tests/parity/bbl-layer-object-labels/two-object.3mf";
const TREE_SUPPORT_FIXTURE: &str = "tests/parity/mk4-tree-support-default-short-edge/default.3mf";
const NORMAL_SUPPORT_FIXTURE: &str = "tests/parity/support-continuity/floating-indep0.3mf";
const BOTTOM_FLOW_RATIO_FIXTURE: &str = "tests/parity/start-template-filament/file-indexed.3mf";
const THIN_FILL_CAPTURE_FIXTURE: &str =
    "tests/parity/staggered-inner-seams/x1c-staggered-inner-seams.3mf";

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
    let cases: [ExportCase; 9] = [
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
        (
            "belt-tree-hybrid-compact",
            "tests/parity/belt-tree-support/hybrid-cantilever.3mf",
            &[],
            &["--debug", "0"],
        ),
        (
            "belt-tree-slim-compact",
            "tests/parity/belt-tree-support/slim-shelf.3mf",
            &[],
            &["--debug", "0"],
        ),
        (
            "tower-support-smooth-raft-compact",
            "tests/parity/support-continuity/raft28-type1-smooth-tower.3mf",
            &[],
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
fn tree_support_raft_first_layer_is_not_dropped() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = "tests/parity/support-blocker-sliced/x1c-porch-support-enabled.3mf";
    let root = case_root("tree-support-raft-first-layer");
    let saved = save_project(&runner, &root, fixture);
    let saved = with_settings(
        &saved,
        &[
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("support_style", "tree_slim"),
            ("support_on_build_plate_only", "0"),
            ("raft_layers", "3"),
        ],
    );
    compare_saved_case(
        &runner,
        &Case {
            name: "tree-support-raft-first-layer",
            fixture,
            args: &[
                "--debug",
                "0",
                "--slice",
                "0",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 0,
            stderr: false,
            prepare: &["out"],
        },
        &saved,
    );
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

#[test]
fn slicedata_export_and_cross_load_match_native_on_multi_extruder_objects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_case(
        &runner,
        &Case {
            name: "export-slicedata-multi-extruder-two-object",
            fixture: TWO_OBJECT_MULTI_EXTRUDER,
            args: &[
                "--debug",
                "0",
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

    let raw = fs::read(repo_root().join(TWO_OBJECT_MULTI_EXTRUDER)).unwrap();
    let overridden = with_settings(&raw, &[("sparse_infill_filament_id", "2")]);
    compare_saved_case(
        &runner,
        &Case {
            name: "export-slicedata-feature-filament-override",
            fixture: TWO_OBJECT_MULTI_EXTRUDER,
            args: &[
                "--debug",
                "0",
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
        &overridden,
    );

    // Verify bidirectional Native <-> Ares object-form slicedata cross-load succeeds
    // without Print::load_cached_data region hash mismatch (ret=-56, Print.cpp:7015-7032).
    // Exported polylines are converted to the object form read by Print.cpp:6325-6353
    // while leaving every layer_regions[*].config_hash untouched.
    let root = case_root("cross-load-multi-extruder");
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let load_args = [
        "--debug",
        "2",
        "--logfile",
        "slice.log",
        "--load-slicedata",
        "cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    for (source, exporter) in [
        ("native-cache", runner.bin().as_path()),
        ("ares-cache", ares_bin),
    ] {
        let exp_dir = root.join(format!("{source}-export"));
        fs::create_dir_all(exp_dir.join("out/cache")).unwrap();
        fs::write(exp_dir.join("saved.3mf"), &raw).unwrap();
        let exp = run_bin(
            exporter,
            &exp_dir,
            &[
                "--debug",
                "0",
                "--export-slicedata",
                "out/cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
        );
        assert_eq!(exp.status.code(), Some(0), "{source} export failed");

        let mut gcodes = Vec::new();
        for (side, loader, producer) in [
            ("native", runner.bin().as_path(), "OrcaSlicer"),
            ("ares", ares_bin, "Ares"),
        ] {
            let load_dir = root.join(format!("{source}-into-{side}"));
            let plate_dir = load_dir.join("cache/1");
            fs::create_dir_all(&plate_dir).unwrap();
            fs::create_dir_all(load_dir.join("out")).unwrap();
            fs::write(load_dir.join("saved.3mf"), &raw).unwrap();
            for entry in fs::read_dir(exp_dir.join("out/cache/1")).unwrap() {
                let path = entry.unwrap().path();
                let obj_json = fs::read(&path).unwrap();
                let object_form = serde_json::to_vec(&repaired(&obj_json)).unwrap();
                fs::write(plate_dir.join(path.file_name().unwrap()), object_form).unwrap();
            }
            let load = run_bin(loader, &load_dir, &load_args);
            assert_eq!(
                load.status.code(),
                Some(0),
                "{source} -> {side} load failed"
            );
            let log = fs::read_to_string(load_dir.join("slice.log")).unwrap_or_default();
            assert!(
                !log.contains("load Slicing data error") && !log.contains("switch normal slicing"),
                "{source} -> {side}: unexpected slicedata fallback in slice.log:\n{log}"
            );
            gcodes.push(normalized(
                &fs::read(load_dir.join("out/plate_1.gcode")).unwrap(),
                producer,
            ));
        }
        assert_eq!(
            gcodes[1], gcodes[0],
            "{source}: Ares vs Native loaded G-code differs at {root:?}"
        );
    }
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

#[test]
fn slicedata_export_prebaked_bottom_flow_ratio_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_case(
        &runner,
        &Case {
            name: "export-slicedata-bottom-flow-ratio",
            fixture: BOTTOM_FLOW_RATIO_FIXTURE,
            args: &[
                "--debug",
                "0",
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

#[test]
fn slicedata_export_keeps_unsimplified_thin_fills_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("thin-fills-unsimplified");
    for side in ["native", "ares"] {
        let cwd = root.join(side);
        fs::create_dir_all(cwd.join("out/cache")).unwrap();
        fs::copy(
            repo_root().join(THIN_FILL_CAPTURE_FIXTURE),
            cwd.join("saved.3mf"),
        )
        .unwrap();
    }
    let args = [
        "--debug",
        "0",
        "--export-slicedata",
        "out/cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &root.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares"),
        &args,
    );
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let thin_fills = |side: &str| -> serde_json::Value {
        let bytes = fs::read(root.join(side).join("out/cache/1/obj_133.json")).unwrap();
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["layers"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|layer| layer["layer_regions"].as_array().unwrap().iter())
            .map(|region| region["thin_fills"].clone())
            .collect::<Vec<_>>()
            .into()
    };
    assert_eq!(thin_fills("ares"), thin_fills("native"), "{root:?}");
}
