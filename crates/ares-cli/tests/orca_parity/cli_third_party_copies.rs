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
        let second = item.replace(" 110 110 5\"", " 130 110 5\"");
        model.replace(item, &format!("{item}\n{second}"))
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
