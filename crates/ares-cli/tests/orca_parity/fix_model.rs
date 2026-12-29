//! Fix Model wasm route against original 2.5.5 `--repair` on damaged meshes.

use std::{ffi::OsString, fs, path::Path};

use super::cli_no_check::run;
use super::fix_model_meshes::{
    Mesh, degenerate_faces, duplicated_faces, fixture, flipped_faces, mesh_stats,
    non_manifold_edges, open_edges, read_mesh, several_shells,
};
use crate::{artifacts, runner::OrcaRunner};

const CASES: [(&str, fn() -> Mesh); 6] = [
    ("open-edges", open_edges),
    ("flipped-faces", flipped_faces),
    ("duplicated-faces", duplicated_faces),
    ("degenerate-faces", degenerate_faces),
    ("non-manifold-edges", non_manifold_edges),
    ("several-shells", several_shells),
];

#[test]
fn fix_model_wasm_matches_native_cli_repair_on_damaged_meshes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, make_mesh) in CASES {
        check_case(&runner, name, make_mesh());
    }
}

fn check_case(runner: &OrcaRunner, name: &str, mesh: Mesh) {
    let root = tempfile::Builder::new()
        .prefix(&format!("fix-model-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let raw = root.join("raw.3mf");
    fs::write(&raw, fixture(&mesh)).unwrap();
    let resaved = resave(runner, &root, &raw);
    let expected = root.join("native-repaired.3mf");
    let native = run(
        runner.bin(),
        &root,
        "native-repair",
        &[
            OsString::from("--repair"),
            OsString::from("--export-3mf"),
            expected.as_os_str().to_owned(),
            resaved.as_os_str().to_owned(),
        ],
    );
    assert_eq!(native.status.code(), Some(0), "{name}: {root:?}");
    let expected_bytes = fs::read(&expected).unwrap();

    let mut wasm =
        ares_wasm::PlaterSession::from_bytes(fs::read(&resaved).unwrap(), "input.3mf".to_owned())
            .unwrap_or_else(|error| panic!("{name}: load: {error}"));
    let before: serde_json::Value = serde_json::from_str(&wasm.scene().metadata()).unwrap();
    let report: serde_json::Value =
        serde_json::from_str(&wasm.fix_model(vec![0], true).unwrap()).unwrap();
    assert!(
        report["failed"].as_array().unwrap().is_empty(),
        "{name}: repair failed: {report}"
    );
    assert!(
        report["repaired"].as_array().unwrap().len()
            + report["unchanged"].as_u64().unwrap_or(0) as usize
            == 1,
        "{name}: outcome {report}"
    );
    let saved = wasm.save_project(None).unwrap();
    let actual = read_mesh(&saved);
    let expected = read_mesh(&expected_bytes);
    assert_eq!(actual.0, expected.0, "{name}: repaired vertices {root:?}");
    assert_eq!(actual.1, expected.1, "{name}: repaired triangles {root:?}");
    assert_eq!(
        mesh_stats(&saved),
        mesh_stats(&expected_bytes),
        "{name}: saved mesh_stat {root:?}"
    );
    let after: serde_json::Value = serde_json::from_str(&wasm.scene().metadata()).unwrap();
    let before_object = &before["objects"][0];
    let after_object = &after["objects"][0];
    assert_eq!(
        after_object["warning"], false,
        "{name}: warning after repair"
    );
    assert_eq!(
        after_object["openEdges"], 0,
        "{name}: open edges after repair"
    );
    if name == "open-edges" {
        assert_eq!(before_object["warning"], true, "{name}: before warning");
    }
    if report["repaired"].as_array().unwrap().len() == 1 {
        assert_eq!(after_object["repairedErrors"], 0, "{name}: stats reset");
    }
    let layout: serde_json::Value = serde_json::from_str(&wasm.layout().unwrap()).unwrap();
    assert_eq!(
        layout["objects"][0]["instances"].as_array().unwrap().len(),
        1
    );
}

fn resave(runner: &OrcaRunner, root: &Path, raw: &Path) -> std::path::PathBuf {
    let resaved = root.join("resaved.3mf");
    let output = run(
        runner.bin(),
        root,
        "resave",
        &[
            OsString::from("--export-3mf"),
            resaved.as_os_str().to_owned(),
            raw.as_os_str().to_owned(),
        ],
    );
    assert_eq!(output.status.code(), Some(0), "resave {root:?}");
    resaved
}
