use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const GEOMETRY_IMPORT: [&str; 6] = [
    "tests/parity/three-mf-geometry-import/malformed-project-config.3mf",
    "tests/parity/three-mf-geometry-import/other-empty.3mf",
    "tests/parity/three-mf-geometry-import/other-nonempty.3mf",
    "tests/parity/three-mf-geometry-import/other-unknown-project-config.3mf",
    "tests/parity/three-mf-geometry-import/prusa-empty.3mf",
    "tests/parity/three-mf-geometry-import/prusa-nonempty.3mf",
];
const ARRANGE_PROJECT: &str = "tests/parity/cli-arrange-copies/fa-n2sup.3mf";

#[test]
fn cli_inspect_mesh_grounds_non_bbl_3mf_geometry_like_native() {
    for (index, fixture) in GEOMETRY_IMPORT.iter().enumerate() {
        compare_project(&format!("geometry-{index}"), fixture);
    }
}

#[test]
fn cli_inspect_mesh_keeps_non_bbl_3mf_settings_and_arranges_like_native() {
    compare_project("arrange", ARRANGE_PROJECT);
}

fn compare_project(label: &str, fixture: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("inspect-nonbbl-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::copy(repo_root().join(fixture), &input).unwrap();
    let args: Vec<OsString> = [
        OsString::from("--inspect-mesh"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input.into_os_string(),
    ]
    .into_iter()
    .collect();
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    let files = |engine: &str| {
        inventory(&root.join(engine).join("cwd"))
            .into_iter()
            .filter(|name| !name.ends_with(".log"))
            .collect::<Vec<_>>()
    };
    assert_eq!(files("ares"), files("native"), "{root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/out/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}
