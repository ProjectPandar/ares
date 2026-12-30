#![cfg(target_os = "linux")]
//! Fix Model wasm route against original 2.5.5 `--repair` on damaged meshes.

use std::{ffi::OsString, fs, path::Path, process::Command};

use super::cli_no_check::run;
use super::fix_model_meshes::{
    Mesh, degenerate_faces, duplicated_faces, fixture, flipped_faces, mesh_stats,
    non_manifold_edges, open_edges, read_mesh, several_shells,
};
use crate::{artifacts, runner::OrcaRunner};

type MeshCase = (&'static str, fn() -> Mesh);
const CASES: [MeshCase; 6] = [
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
    let before: serde_json::Value =
        serde_json::from_str(&wasm.scene().unwrap().metadata()).unwrap();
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
    let saved = wasm.save_project(None, None, None).unwrap();
    let actual = read_mesh(&saved);
    let expected = read_mesh(&expected_bytes);
    assert_eq!(actual.0, expected.0, "{name}: repaired vertices {root:?}");
    assert_eq!(actual.1, expected.1, "{name}: repaired triangles {root:?}");
    assert_eq!(
        mesh_stats(&saved),
        mesh_stats(&expected_bytes),
        "{name}: saved mesh_stat {root:?}"
    );
    let after: serde_json::Value = serde_json::from_str(&wasm.scene().unwrap().metadata()).unwrap();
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

#[test]
fn fix_model_window_rules_match_native_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_FIX_MODEL_BIN").map(std::path::PathBuf::from)
    else {
        eprintln!("SKIPPED: ARES_ORCA_FIX_MODEL_BIN is unset; probe comparison not executed");
        return;
    };
    let fixtures = crate::runner::repo_root().join("tests/parity/fix-model");
    for (fixture, mode, keep) in [
        ("damaged-open.3mf", "object", "0"),
        ("damaged-open.3mf", "object", "1"),
        ("damaged-open.3mf", "volume", "0"),
        ("damaged-open-floating.3mf", "object", "0"),
        ("damaged-painted.3mf", "object", "0"),
        ("damaged-painted.3mf", "object", "1"),
    ] {
        let root = tempfile::Builder::new()
            .prefix("fix-model-probe-")
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = fixtures.join(fixture);
        let saved_native = root.join("native.3mf");
        let manifest = root.join("manifest.json");
        let output = Command::new(&probe)
            .args([mode, keep])
            .arg(&input)
            .arg(&saved_native)
            .arg(&manifest)
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{fixture} {mode} keep={keep}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let native: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        assert_eq!(
            native["source_pin"],
            "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a"
        );

        let mut wasm =
            ares_wasm::PlaterSession::from_bytes(fs::read(&input).unwrap(), fixture.to_owned())
                .unwrap();
        let before: serde_json::Value =
            serde_json::from_str(&wasm.scene().unwrap().metadata()).unwrap();
        compare_health(&before["objects"][0], &native["before"][0]);
        let keep = keep == "1";
        let report: serde_json::Value = serde_json::from_str(&if mode == "volume" {
            wasm.fix_model_volumes(0, vec![0], keep).unwrap()
        } else {
            wasm.fix_model(vec![0], keep).unwrap()
        })
        .unwrap();
        assert_eq!(report["repaired"], native["outcomes"]["repaired"]);
        assert_eq!(report["failed"], native["failed"]);
        assert_eq!(report["unchanged"], native["outcomes"]["unchanged"]);
        assert_eq!(
            report["paintingRemoved"],
            native["outcomes"]["painting_removed"]
        );
        assert_eq!(report["message"], native["message"]);
        assert_eq!(
            report["paintingNotice"].as_str().unwrap_or(""),
            native["painting_notice"]
        );
        if fixture == "damaged-painted.3mf" && !keep {
            assert_eq!(report["paintingRemoved"], true);
            assert_eq!(
                report["paintingNotice"],
                "Custom supports and color painting were removed before repairing."
            );
        }
        let after: serde_json::Value =
            serde_json::from_str(&wasm.scene().unwrap().metadata()).unwrap();
        compare_health(&after["objects"][0], &native["after"][0]);
        let layout: serde_json::Value = serde_json::from_str(&wasm.layout().unwrap()).unwrap();
        let instance_z = layout["objects"][0]["instances"][0]["matrix"][14]
            .as_f64()
            .unwrap();
        if fixture == "damaged-open-floating.3mf"
            && report["repaired"].as_array().unwrap().len() == 1
        {
            assert!(
                (instance_z - 5.0).abs() < 1e-9,
                "{fixture}: grounded z {instance_z}"
            );
            assert!(native["after"][0]["min_z"].as_f64().unwrap().abs() < 1e-6);
        }
        let saved = read_mesh(&wasm.save_project(None, None, None).unwrap());
        let expected = read_mesh(&fs::read(&saved_native).unwrap());
        assert_eq!(
            saved.0, expected.0,
            "{fixture} {mode} keep={keep}: saved vertices"
        );
        assert_eq!(
            saved.1, expected.1,
            "{fixture} {mode} keep={keep}: saved triangles"
        );
        let stats = mesh_stats(&wasm.save_project(None, None, None).unwrap());
        let native_stats = &native["reopened"][0]["volumes"][0]["mesh_stat"];
        for (key, value) in native_stats.as_object().unwrap() {
            assert_eq!(
                stats[0].get(key).copied(),
                Some(value.as_i64().unwrap() as i32),
                "{fixture} {mode} keep={keep}: mesh_stat {key}"
            );
        }
    }
}

fn compare_health(actual: &serde_json::Value, native: &serde_json::Value) {
    assert_eq!(actual["openEdges"], native["mesh_health"]["open_edges"]);
    assert_eq!(
        actual["repairedErrors"],
        native["mesh_health"]["repaired_errors"]
    );
    assert_eq!(actual["warningTooltip"], native["tooltip"]);
    assert_eq!(actual["infoErrors"], native["info_errors"]);
    for (index, volume) in native["volumes"].as_array().unwrap().iter().enumerate() {
        assert_eq!(actual["volumes"][index]["openEdges"], volume["open_edges"]);
        assert_eq!(
            actual["volumes"][index]["repairedErrors"],
            volume["repaired_errors"]
        );
    }
}
