#![cfg(target_os = "linux")]
//! `bbs_3mf.cpp:2140-2185`, `1286-1289`: third-party copies split unless published.

use std::{ffi::OsString, fs, path::PathBuf};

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

fn fixture(label: &str, published: Option<&str>) -> (PathBuf, PathBuf) {
    fixture_copies(label, published, 2)
}

fn fixture_copies(label: &str, published: Option<&str>, copies: usize) -> (PathBuf, PathBuf) {
    let root = tempfile::Builder::new()
        .prefix(&format!("third-party-copies-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let rewritten = rewrite_project(&source, |name, text| {
        if name != "3D/3dmodel.model" {
            return text.to_owned();
        }
        let mut model = text
            .lines()
            .filter(|line| {
                !line.contains("<metadata name=\"Application\">")
                    && !line.contains("<metadata name=\"OrcaSlicer\">")
                    && !line.contains("BambuStudio:3mfVersion")
            })
            .collect::<Vec<_>>()
            .join("\n");
        if let Some(flag) = published {
            model = model.replace(
                " <metadata name=\"Copyright\">",
                &format!(" <metadata name=\"orca_published\">{flag}</metadata>\n <metadata name=\"Copyright\">"),
            );
        }
        let item = model.lines().find(|line| line.contains("<item ")).unwrap();
        let mut extra = Vec::new();
        for index in 1..copies {
            extra.push(item.replace(" 110 110 5\"", &format!(" {} 110 5\"", 110 + 20 * index)));
        }
        model.replace(item, &format!("{item}\n{}", extra.join("\n")))
    });
    let file = root.join("copies.3mf");
    fs::write(&file, rewritten).unwrap();
    (root, file)
}

fn compare(label: &str, published: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, file) = fixture(label, published);
    let argv: Vec<OsString> = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        file.into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(ares, native, "{root:?}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let report = fs::read(cwd.join("out/result.json")).unwrap();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        (files, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{root:?}");
    let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
    assert!(read("ares") == read("native"), "G-code differs: {root:?}");
}

#[test]
fn unpublished_copies_become_objects() {
    compare("plain", None);
    compare("pub0", Some("0"));
}

#[test]
fn published_copies_stay_on_one_object() {
    compare("pub1", Some("1"));
}

fn compare_run(
    label: &str,
    published: Option<&str>,
    copies: usize,
    extra: &[&str],
) -> Option<(PathBuf, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let (root, file) = fixture_copies(label, published, copies);
    let mut argv: Vec<OsString> = extra.iter().map(OsString::from).collect();
    argv.push(file.clone().into_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(ares, native, "{root:?}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let report = fs::read(cwd.join("result.json"))
            .or_else(|_| fs::read(cwd.join("out/result.json")))
            .unwrap_or_default();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        let contents: Vec<_> = files
            .iter()
            .filter(|name| !name.ends_with('/') && !name.ends_with(".3mf"))
            .map(|name| {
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
                (name.clone(), bytes)
            })
            .collect();
        (files, contents, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{root:?}");
    Some((root, file))
}

#[test]
fn slice_plate_number_keeps_split_object_name() {
    let Some((root, _)) = compare_run("slice1", None, 2, &["--slice", "1", "--outputdir", "out"])
    else {
        return;
    };
    let native = gcode(&root.join("native/cwd"));
    let ares = gcode(&root.join("ares/cwd"));
    assert_eq!(ares, native, "{root:?}");
}

#[test]
fn unpublished_copy_stl_exports_keep_every_copy_and_bytes() {
    for copies in [2, 3] {
        let Some((root, _)) = compare_run(
            &format!("stl-{copies}"),
            None,
            copies,
            &["--export-stl", "--outputdir", "out"],
        ) else {
            return;
        };
        let names = inventory(&root.join("native/cwd"));
        assert!(
            names.iter().any(|name| name.ends_with("obj_2_copies.stl")),
            "{names:?} {root:?}"
        );
        if copies == 3 {
            assert!(
                names.iter().any(|name| name.ends_with("obj_3_copies.stl")),
                "{names:?} {root:?}"
            );
        }
        compare_run(
            &format!("stls-{copies}"),
            None,
            copies,
            &["--export-stls", "out/plural", "--outputdir", "out"],
        );
    }
    let Some((root, _)) = compare_run(
        "stl-published",
        Some("1"),
        2,
        &["--export-stl", "--outputdir", "out"],
    ) else {
        return;
    };
    let names = inventory(&root.join("native/cwd"));
    assert!(
        names.iter().any(|name| name.ends_with("obj_1_cube10.stl")),
        "{names:?} {root:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("obj_2")),
        "{names:?} {root:?}"
    );
}

#[test]
fn export_3mf_plain_copies_sliced_and_unsliced() {
    for (label, extra) in [
        ("unsliced", vec!["--export-3mf", "out/model.3mf"]),
        (
            "sliced-0",
            vec!["--slice", "0", "--export-3mf", "out/model.3mf"],
        ),
        (
            "sliced-1",
            vec!["--slice", "1", "--export-3mf", "out/model.3mf"],
        ),
    ] {
        let Some((root, _)) = compare_run(label, None, 2, &extra) else {
            return;
        };
        if label.starts_with("sliced") {
            super::export_3mf_sliced::compare_sliced_archives(
                &root.join("native/cwd/out/model.3mf"),
                &root.join("ares/cwd/out/model.3mf"),
            );
        } else {
            super::export_3mf::compare_archive_members(
                &super::export_3mf::archive_members(&root.join("native/cwd/out/model.3mf")),
                &super::export_3mf::archive_members(&root.join("ares/cwd/out/model.3mf")),
                &root.join("ares/cwd/out/model.3mf"),
            );
        }
    }
}

#[test]
fn repeated_orca_published_uses_last_value() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("third-party-published-last-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let rewritten = rewrite_project(&source, |name, text| {
        if name != "3D/3dmodel.model" {
            return text.to_owned();
        }
        let mut model = text
            .lines()
            .filter(|line| {
                !line.contains("<metadata name=\"Application\">")
                    && !line.contains("<metadata name=\"OrcaSlicer\">")
                    && !line.contains("BambuStudio:3mfVersion")
            })
            .collect::<Vec<_>>()
            .join("\n");
        model = model.replace(
            " <metadata name=\"Copyright\">",
            " <metadata name=\"orca_published\">1</metadata>\n <metadata name=\"orca_published\">0</metadata>\n <metadata name=\"Copyright\">",
        );
        let item = model.lines().find(|line| line.contains("<item ")).unwrap();
        let second = item.replace(" 110 110 5\"", " 130 110 5\"");
        model.replace(item, &format!("{item}\n{second}"))
    });
    let file = root.join("copies.3mf");
    fs::write(&file, rewritten).unwrap();
    let argv: Vec<OsString> = ["--slice", "0", "--outputdir", "out", file.to_str().unwrap()]
        .into_iter()
        .map(OsString::from)
        .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(ares, native, "{root:?}");
    assert_eq!(
        gcode(&root.join("ares/cwd")),
        gcode(&root.join("native/cwd")),
        "{root:?}"
    );
}
