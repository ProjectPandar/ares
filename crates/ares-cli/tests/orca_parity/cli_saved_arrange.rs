#![cfg(target_os = "linux")]
//! Auto-arrangement of marked saved projects and sliced export object ids.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
        export_3mf_sliced_rejection::rewrite_project,
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

fn compare(label: &str, input: &str, actions: &[&str]) -> Option<PathBuf> {
    compare_path(label, &repo_root().join(input), actions)
}

fn compare_path(label: &str, input: &Path, actions: &[&str]) -> Option<PathBuf> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-arrange-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut argv: Vec<OsString> = actions.iter().map(OsString::from).collect();
    argv.push(input.as_os_str().to_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{label}");
    assert_eq!(ares.stdout, native.stdout, "{label}");
    assert_eq!(ares.stderr, native.stderr, "{label}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        let mut contents = Vec::new();
        for name in &files {
            if name.ends_with('/') || name.ends_with(".3mf") {
                continue;
            }
            let bytes = if name.ends_with(".gcode") {
                gcode(&cwd)
            } else {
                fs::read(cwd.join(name)).unwrap()
            };
            let bytes = if name == "result.json" || name == "out/result.json" {
                result_comparison_bytes(&bytes)
            } else {
                bytes
            };
            contents.push((name.clone(), bytes));
        }
        (files, contents)
    };
    assert_eq!(observe("ares"), observe("native"), "{label}");
    for name in inventory(&root.join("native/cwd")) {
        if !name.ends_with(".3mf") {
            continue;
        }
        let native = root.join("native/cwd").join(&name);
        let ares = root.join("ares/cwd").join(&name);
        if name.starts_with("Metadata/") {
            continue;
        }
        if actions.contains(&"--slice") {
            super::export_3mf_sliced::compare_sliced_archives(&native, &ares);
        } else {
            super::export_3mf::compare_archive_members(
                &super::export_3mf::archive_members(&native),
                &super::export_3mf::archive_members(&ares),
                &ares,
            );
        }
    }
    Some(root)
}

#[test]
fn marked_saved_project_auto_arrange_keeps_original_position() {
    let fixture = "tests/parity/closest-lines/single.3mf";
    for (label, actions) in [
        ("stl", vec!["--export-stl", "--outputdir", "out"]),
        (
            "stls",
            vec!["--export-stls", "out/plural", "--outputdir", "out"],
        ),
        ("3mf", vec!["--export-3mf", "out/model.3mf"]),
        (
            "stl-arrange2",
            vec!["--export-stl", "--arrange", "2", "--outputdir", "out"],
        ),
        (
            "3mf-arrange2",
            vec!["--export-3mf", "out/model.3mf", "--arrange", "2"],
        ),
    ] {
        let Some(root) = compare(label, fixture, &actions) else {
            return;
        };
        let stl = root.join("native/cwd/out/stl/obj_1_overhang.stl");
        if stl.is_file() {
            assert!(fs::metadata(stl).unwrap().len() > 84, "{label}");
        }
    }
}

#[test]
fn two_plate_marked_project_exports_without_auto_arrange() {
    let fixture = "tests/parity/validation/print-bed-two-plates.3mf";
    for (label, actions) in [
        ("stl", vec!["--export-stl", "--outputdir", "out"]),
        (
            "stls",
            vec!["--export-stls", "out/plural", "--outputdir", "out"],
        ),
        ("3mf", vec!["--export-3mf", "out/model.3mf"]),
        (
            "stl-arrange2",
            vec!["--export-stl", "--arrange", "2", "--outputdir", "out"],
        ),
        (
            "3mf-arrange2",
            vec!["--export-3mf", "out/model.3mf", "--arrange", "2"],
        ),
    ] {
        compare(label, fixture, &actions);
    }
}

#[test]
fn h2c_marked_project_export_keeps_native_tower_coordinate() {
    compare(
        "h2c",
        "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf",
        &["--export-3mf", "out/model.3mf"],
    );
}

#[test]
fn sliced_marked_project_keeps_native_plate_object_id() {
    for plate in ["0", "1"] {
        let Some(root) = compare(
            &format!("slice-{plate}"),
            "tests/parity/orca_cli_ender3.3mf",
            &[
                "--slice",
                plate,
                "--outputdir",
                "out",
                "--export-3mf",
                "x.3mf",
            ],
        ) else {
            return;
        };
        super::export_3mf_sliced::compare_sliced_archives(
            &root.join("native/cwd/out/x.3mf"),
            &root.join("ares/cwd/out/x.3mf"),
        );
    }
}

#[test]
fn non_bbl_saved_project_keeps_native_plate_object_id() {
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let non_bbl = rewrite_project(&source, |name, text| {
        if name != "3D/3dmodel.model" {
            return text.to_owned();
        }
        text.replace("BambuStudio-02.06.00.51", "Cura-5.0.0")
            .replace(" <metadata name=\"OrcaSlicer\">2.4.2</metadata>\n", "")
    });
    let dir = tempfile::Builder::new()
        .prefix("saved-arrange-nonbbl-src-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = dir.join("nonbbl.3mf");
    fs::write(&input, non_bbl).unwrap();
    for plate in ["0", "1"] {
        for (arrange_label, arrange) in [("auto", None), ("0", Some("0")), ("1", Some("1"))] {
            let mut actions = vec![
                "--slice",
                plate,
                "--outputdir",
                "out",
                "--export-3mf",
                "x.3mf",
            ];
            if let Some(mode) = arrange {
                actions.extend(["--arrange", mode]);
            }
            if compare_path(
                &format!("nonbbl-s{plate}-a{arrange_label}"),
                &input,
                &actions,
            )
            .is_none()
            {
                return;
            }
        }
    }
}
