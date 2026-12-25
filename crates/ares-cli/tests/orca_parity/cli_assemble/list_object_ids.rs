use std::{fs, path::Path};

use serde_json::json;

use super::route_harness::{
    assert_equal_outputs, parity_fixture, preset_paths, run_ares, run_native,
};
use crate::runner::OrcaRunner;

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-objid-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, rel: &str, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn load_assemble_list_object_ids_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let cube_small = fs::read(parity_fixture("cube08.stl")).unwrap();
    let cube_obj = fs::read(parity_fixture("convert-unit-inputs/cube.obj")).unwrap();

    let cases: &[(&str, serde_json::Value)] = &[
        (
            "1p-arranged",
            json!({
                "plates": [{
                    "plate_name": "p1",
                    "need_arrange": true,
                    "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1]}]
                }]
            }),
        ),
        (
            "1p-fixed",
            json!({
                "plates": [{
                    "plate_name": "p1",
                    "need_arrange": false,
                    "objects": [{
                        "path": "in/a.stl",
                        "count": 1,
                        "filaments": [1],
                        "pos_x": [100.0],
                        "pos_y": [100.0],
                        "pos_z": [0.0]
                    }]
                }]
            }),
        ),
        (
            "count-2-ungrouped",
            json!({
                "plates": [{
                    "plate_name": "p1",
                    "need_arrange": true,
                    "objects": [{"path": "in/a.stl", "count": 2, "filaments": [1]}]
                }]
            }),
        ),
        (
            "count-2-grouped",
            json!({
                "plates": [{
                    "plate_name": "p1",
                    "need_arrange": true,
                    "objects": [{
                        "path": "in/a.stl",
                        "count": 2,
                        "filaments": [1],
                        "assemble_index": [1, 1]
                    }]
                }]
            }),
        ),
        (
            "two-stl-grouped",
            json!({
                "plates": [{
                    "plate_name": "p1",
                    "need_arrange": true,
                    "objects": [
                        {"path": "in/a.stl", "count": 1, "filaments": [1], "assemble_index": [1]},
                        {"path": "in/b.stl", "count": 1, "filaments": [1], "assemble_index": [1]}
                    ]
                }]
            }),
        ),
        (
            "obj-single",
            json!({
                "plates": [{
                    "plate_name": "p1",
                    "need_arrange": true,
                    "objects": [{"path": "in/m.obj", "count": 1, "filaments": [1]}]
                }]
            }),
        ),
    ];

    for (name, manifest) in cases {
        let label = format!("d6-{name}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/a.stl", &cube);
        write_pair(&n, &a, "in/b.stl", &cube_small);
        write_pair(&n, &a, "in/m.obj", &cube_obj);
        let bytes = serde_json::to_vec(manifest).unwrap();
        write_pair(&n, &a, "in/list.json", &bytes);
        let args = [
            "--load-assemble-list",
            "in/list.json",
            "--slice",
            "0",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{label}: native code");
        assert_equal_outputs(&label, &native, &ares);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log lines");
    }
}
