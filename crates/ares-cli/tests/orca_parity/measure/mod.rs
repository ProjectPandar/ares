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
