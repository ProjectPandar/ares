//! Live exact-bit comparison of `ares_core::measure` with the OrcaSlicer
//! `Measure.cpp` probe built from `tools/chain-probe/measure-probe.nix`.
//! Inputs are constructed in Rust; no recorded probe outputs are committed.

mod ares;
mod build;
mod meshes;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value, json};

use crate::native_environment;
use build::{Click, Fixture, Pairs};

fn bits32(v: f32) -> String {
    format!("0x{:08x}", v.to_bits())
}
fn bits64(v: f64) -> String {
    format!("0x{:016x}", v.to_bits())
}
fn vec_hex(v: [f64; 3]) -> Value {
    Value::Array(vec![
        json!(bits64(v[0])),
        json!(bits64(v[1])),
        json!(bits64(v[2])),
    ])
}
fn click_json(c: &Click) -> Value {
    let mut o = Map::new();
    o.insert("face".into(), Value::from(c.face));
    o.insert("point".into(), vec_hex(c.point));
    o.insert("only_select_plane".into(), Value::Bool(c.only_select_plane));
    o.insert("transform".into(), Value::from(c.transform));
    Value::Object(o)
}
fn spec_json(f: &Fixture) -> Value {
    let vertices: Vec<Value> = f
        .vertices
        .iter()
        .map(|v| {
            Value::Array(vec![
                json!(bits32(v[0])),
                json!(bits32(v[1])),
                json!(bits32(v[2])),
            ])
        })
        .collect();
    let indices: Vec<Value> = f
        .triangles
        .iter()
        .map(|t| json!([t[0], t[1], t[2]]))
        .collect();
    let mut transforms = Map::new();
    for (name, m) in &f.transforms {
        let mut entries = Vec::with_capacity(16);
        for row in m {
            for &v in row {
                entries.push(json!(bits64(v)));
            }
        }
        transforms.insert((*name).into(), Value::Array(entries));
    }
    let clicks: Vec<Value> = f.clicks.iter().map(click_json).collect();
    let pairs = match &f.pairs {
        Pairs::All => json!("all"),
        Pairs::None => json!("none"),
        Pairs::Types(types) => json!(types),
    };
    json!({
        "name": f.name,
        "vertices": vertices,
        "indices": indices,
        "transforms": Value::Object(transforms),
        "clicks": clicks,
        "pairs": pairs,
    })
}

fn artifact_dir(root: Option<&Path>) -> PathBuf {
    tempfile::Builder::new()
        .prefix("measure-probe-")
        .tempdir_in(root.unwrap_or_else(|| Path::new(".")))
        .unwrap()
        .keep()
}

fn run_probe(binary: &Path, spec: &Value, dir: &Path, name: &str) -> Value {
    let spec_path = dir.join("spec.json");
    fs::write(&spec_path, spec.to_string()).unwrap();
    let output = Command::new(binary).arg(&spec_path).output().unwrap();
    fs::write(dir.join("probe.stdout"), &output.stdout).unwrap();
    fs::write(dir.join("probe.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "measure probe failed for {name}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn measure_probe_matches_upstream_exact_bits() {
    let Some(binary) = native_environment::binary("ARES_ORCA_MEASURE_BIN") else {
        return;
    };
    let root = native_environment::value("ARES_PARITY_ARTIFACT_ROOT").map(PathBuf::from);
    if let Some(root) = &root {
        assert!(root.is_absolute());
        fs::create_dir_all(root).unwrap();
    }
    for fixture in meshes::fixtures() {
        let spec = spec_json(&fixture);
        let dir = artifact_dir(root.as_deref());
        let probe = run_probe(&binary, &spec, &dir, fixture.name);
        let actual = ares::run_fixture(&spec);
        if actual != probe {
            fs::write(
                dir.join("ares.json"),
                serde_json::to_string(&actual).unwrap(),
            )
            .unwrap();
            assert_eq!(actual, probe, "measure probe mismatch for {}", fixture.name);
        }
        eprintln!(
            "measure probe {}: exact bits match ({})",
            fixture.name,
            dir.display()
        );
    }
}

#[test]
fn assemble_probe_actions_match_core_exact_bits() {
    use ares_core::PlaterSession;
    use ares_core::plater::SelectionScaleMode;
    let Some(binary) = native_environment::binary("ARES_ORCA_MEASURE_BIN") else {
        return;
    };
    let cubes: &[u8] =
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/whole-cubes-off.3mf");
    let load = || PlaterSession::load(cubes.to_vec()).unwrap();
    let session0 = load();
    let object0 = &session0.project().objects()[0];
    let volume0 = &object0.volumes()[0];
    let mesh = volume0.mesh();
    let vertices: Vec<Value> = mesh
        .vertices()
        .iter()
        .map(|v| {
            Value::Array(vec![
                json!(bits32(v.x as f32)),
                json!(bits32(v.y as f32)),
                json!(bits32(v.z as f32)),
            ])
        })
        .collect();
    let indices: Vec<Value> = mesh.triangles().iter().map(|t| json!(t)).collect();
    let mut transforms = Map::new();
    let matrix_bits = |m: ares_core::Transform3d| {
        let rows = m.as_matrix();
        let mut out = Vec::with_capacity(16);
        for row in rows {
            for v in row {
                out.push(json!(bits64(v)));
            }
        }
        Value::Array(out)
    };
    transforms.insert(
        "a".into(),
        matrix_bits(session0.project().objects()[0].instances()[0].transform()),
    );
    transforms.insert(
        "b".into(),
        matrix_bits(session0.project().objects()[1].instances()[0].transform()),
    );
    let cases: [(&str, f64); 5] = [
        ("parallel", 0.0),
        ("center_coincidence", 0.0),
        ("reverse_rotation", 0.0),
        ("around_center", 30.0),
        ("parallel_distance", 4.0),
    ];
    for (action, value) in cases {
        let spec = json!({
            "name": format!("assemble-{action}"),
            "vertices": vertices,
            "indices": indices,
            "transforms": transforms,
            "pairs": "none",
            "clicks": [],
            "actions": [{
                "action": action,
                "same_object": false,
                "inst_a": "a",
                "inst_b": "b",
                "vol_a": "identity",
                "vol_b": "identity",
                "face_a": 0,
                "face_b": 0,
                "value": value,
            }],
        });
        let probe = run_probe(
            &binary,
            &spec,
            &Path::new("."),
            &format!("assemble-{action}"),
        );
        let mut session = load();
        let _: Value = serde_json::from_str(
            &session
                .assemble_open(&[0, 0, 0, 1, 0, 0], false, SelectionScaleMode::Instance)
                .unwrap(),
        )
        .unwrap();
        let pick = |session: &mut PlaterSession, object: usize, face: usize| {
            let volume = &session.project().objects()[object].volumes()[0];
            let world = session.project().objects()[object].instances()[0]
                .transform()
                .then(volume.transform());
            let tri = volume.mesh().triangles()[face];
            let mut sum = [0.0; 3];
            for &index in &tri {
                let q = world.transform_point(volume.mesh().vertices()[index as usize]);
                sum[0] += q.x;
                sum[1] += q.y;
                sum[2] += q.z;
            }
            ares_core::measure::Vec3::new(sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0)
        };
        let p0 = pick(&mut session, 0, 0);
        let _: Value =
            serde_json::from_str(&session.measure_pick((0, 0, 0), 0, p0, false).unwrap()).unwrap();
        let p1 = pick(&mut session, 1, 0);
        let state: Value =
            serde_json::from_str(&session.measure_pick((1, 0, 0), 0, p1, false).unwrap()).unwrap();
        let after: Value = if action == "parallel_distance" {
            serde_json::from_str(&session.assemble_action(action, value).unwrap()).unwrap()
        } else {
            let _ = state;
            serde_json::from_str(&session.assemble_action(action, value).unwrap()).unwrap()
        };
        let actual_inst = matrix_bits(session.project().objects()[1].instances()[0].transform());
        let actual_vol = matrix_bits(session.project().objects()[1].volumes()[0].transform());
        let a = &probe["actions"][0];
        assert_eq!(
            a["b_inst"], actual_inst,
            "b_inst mismatch for {action}: {a:?}"
        );
        assert_eq!(a["b_vol"], actual_vol, "b_vol mismatch for {action}");
        assert_eq!(
            a["warnings"], after["warnings"],
            "warnings mismatch for {action}"
        );
    }
}
