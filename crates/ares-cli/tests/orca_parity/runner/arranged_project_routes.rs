#![cfg(target_os = "linux")]

//! Arranged placement of a project from another application whose 3MF has plate data
//! (`OrcaSlicer.cpp:4699-4701,5729-5812`), on the slice, export and list routes
//! (spec: docs/architecture/plain-3mf-plate-membership.md).

use std::{ffi::OsString, path::Path};

use serde_json::{Value, json};

use super::{
    OrcaRunner,
    arranged_project_support::{
        CUBE, TwoCubes, argv, compare_export_3mf, compare_export_stl, work_dir,
    },
    sweep_cli_support::compare_cli,
};

fn project(plain: bool, settings: Value) -> TwoCubes<'static> {
    TwoCubes {
        source: "non-bbl.3mf",
        plain,
        one_filament: false,
        settings,
        two_plates: false,
    }
}

/// The objects have to move around a tower in the middle of the bed.
fn central_tower() -> Value {
    json!({"enable_prime_tower": "1", "wipe_tower_x": ["90"], "wipe_tower_y": ["90"]})
}

fn run_case(
    name: &str,
    project: &TwoCubes<'_>,
    args: &[&str],
    cube: bool,
    compare: fn(&Path, &[OsString], &OrcaRunner),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let input = root.join("project.3mf");
    project.write(&input);
    let cube = cube.then(|| super::repo_root().join(CUBE));
    let inputs: Vec<&Path> = std::iter::once(input.as_path())
        .chain(cube.as_deref())
        .collect();
    compare(&root, &argv(args, &inputs), &runner);
}

#[test]
fn plain_project_with_support_filament_arranges_like_native() {
    let settings =
        json!({"enable_support": "1", "support_filament": "2", "enable_prime_tower": "1"});
    let args = ["--slice", "0", "--arrange", "1"];
    run_case(
        "plain-support-",
        &project(true, settings),
        &args,
        false,
        compare_cli,
    );
}

#[test]
fn plain_project_default_arrange_matches_native() {
    let args = ["--slice", "0"];
    run_case(
        "plain-default-",
        &project(true, central_tower()),
        &args,
        false,
        compare_cli,
    );
}

#[test]
fn arranged_3mf_export_matches_native() {
    let args = ["--arrange", "1", "--export-3mf", "arranged.3mf"];
    for (name, plain) in [("export-3mf-", false), ("export-3mf-plain-", true)] {
        run_case(
            name,
            &project(plain, central_tower()),
            &args,
            false,
            compare_export_3mf,
        );
    }
}

#[test]
fn arranged_stl_export_matches_native() {
    let args = ["--arrange", "1", "--export-stl"];
    for (name, plain) in [("export-stl-", false), ("export-stl-plain-", true)] {
        run_case(
            name,
            &project(plain, central_tower()),
            &args,
            false,
            compare_export_stl,
        );
    }
}

#[test]
fn saved_project_and_stl_list_arranges_like_native() {
    for (name, args) in [
        ("list-default-", &["--slice", "0"][..]),
        ("list-arrange-", &["--slice", "0", "--arrange", "1"]),
    ] {
        run_case(
            name,
            &project(false, central_tower()),
            args,
            true,
            compare_cli,
        );
    }
}
