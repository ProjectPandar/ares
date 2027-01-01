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

fn patched_3mf(template: &[u8], from: &str, to: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut input = zip::ZipArchive::new(Cursor::new(template)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(data).unwrap().replace(from, to);
            data = text.into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn transform_matrix_bits(m: ares_core::Transform3d) -> Value {
    let column_major = m.to_column_major();
    let mut out = Vec::with_capacity(16);
    for row in 0..4 {
        for column in 0..4 {
            out.push(json!(bits64(column_major[column * 4 + row])));
        }
    }
    Value::Array(out)
}

fn vec3_hex(v: ares_core::measure::Vec3) -> Value {
    Value::Array(vec![
        json!(bits64(v.0[0])),
        json!(bits64(v.0[1])),
        json!(bits64(v.0[2])),
    ])
}

struct ActionCase<'a> {
    name: &'a str,
    template: &'a [u8],
    from: Option<(&'a str, &'a str)>,
    same_object: bool,
    face_a: usize,
    face_b: usize,
    volume_a: usize,
    volume_b: usize,
    action: &'a str,
    value: f64,
    point: Option<(usize, f64)>, // (axis, delta)
}

#[test]
fn assemble_probe_actions_match_core_exact_bits() {
    use ares_core::PlaterSession;
    use ares_core::plater::SelectionFrame;
    use ares_core::plater::{AssemblyMode, SelectionMode};
    let Some(binary) = native_environment::binary("ARES_ORCA_MEASURE_BIN") else {
        return;
    };
    let root = native_environment::value("ARES_PARITY_ARTIFACT_ROOT").map(PathBuf::from);
    if let Some(root) = &root {
        assert!(root.is_absolute());
        fs::create_dir_all(root).unwrap();
    }
    let cubes: &[u8] =
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/whole-cubes-off.3mf");
    let parts: &[u8] =
        include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf");
    let instance_tf = "1 0 0 0 1 0 0 0 1 128 122 5";
    let instance_new = "0 1.5 0 -0.75 0 0 0 0 2 128 122 5";
    let component_tf = "1 0 0 0 1 0 0 0 1 2 6 0";
    let component_new = "0 1.2 0 -0.6 0 0 0 0 1.5 2 6 0";
    let actions: [(&str, f64); 5] = [
        ("parallel", 0.0),
        ("center_coincidence", 0.0),
        ("reverse_rotation", 0.0),
        ("around_center", 30.0),
        ("parallel_distance", 4.0),
    ];
    let mut cases = Vec::new();
    for (action, value) in actions {
        cases.push(ActionCase {
            name: action,
            template: cubes,
            from: None,
            same_object: false,
            face_a: 0,
            face_b: 0,
            volume_a: 0,
            volume_b: 0,
            action,
            value,
            point: None,
        });
        cases.push(ActionCase {
            name: action,
            template: parts,
            from: None,
            same_object: true,
            face_a: 0,
            face_b: 0,
            volume_a: 0,
            volume_b: 1,
            action,
            value,
            point: None,
        });
        cases.push(ActionCase {
            name: action,
            template: cubes,
            from: Some((instance_tf, instance_new)),
            same_object: false,
            face_a: 0,
            face_b: 0,
            volume_a: 0,
            volume_b: 0,
            action,
            value,
            point: None,
        });
        cases.push(ActionCase {
            name: action,
            template: parts,
            from: Some((component_tf, component_new)),
            same_object: true,
            face_a: 0,
            face_b: 0,
            volume_a: 0,
            volume_b: 1,
            action,
            value,
            point: None,
        });
    }
    cases.push(ActionCase {
        name: "opposite-normals",
        template: cubes,
        from: None,
        same_object: false,
        face_a: 0,
        face_b: 2,
        volume_a: 0,
        volume_b: 0,
        action: "center_coincidence",
        value: 0.0,
        point: None,
    });
    cases.push(ActionCase {
        name: "equal-normals",
        template: cubes,
        from: None,
        same_object: false,
        face_a: 0,
        face_b: 0,
        volume_a: 0,
        volume_b: 0,
        action: "parallel",
        value: 0.0,
        point: None,
    });
    for axis in 0..3 {
        let parts_case = axis == 2;
        cases.push(ActionCase {
            name: "point-point-xyz",
            template: if parts_case { parts } else { cubes },
            from: None,
            same_object: parts_case,
            face_a: 0,
            face_b: 0,
            volume_a: 0,
            volume_b: if parts_case { 1 } else { 0 },
            action: "set_xyz",
            value: 0.0,
            point: Some((axis, 2.0)),
        });
    }
    for case in &cases {
        let bytes = match case.from {
            Some((from, to)) => patched_3mf(case.template, from, to),
            None => case.template.to_vec(),
        };
        let mut session = PlaterSession::load(bytes.clone()).unwrap();
        let key_a = (0usize, 0usize, case.volume_a);
        let key_b = (if case.same_object { 0 } else { 1 }, 0usize, case.volume_b);
        let mesh = session.project().objects()[key_a.0].volumes()[key_a.2].mesh();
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
        let inst_a = session.project().objects()[key_a.0].instances()[key_a.1].transform();
        let inst_b = session.project().objects()[key_b.0].instances()[key_b.1].transform();
        let vol_a = session.project().objects()[key_a.0].volumes()[key_a.2].transform();
        let vol_b = session.project().objects()[key_b.0].volumes()[key_b.2].transform();
        let mut transforms = Map::new();
        transforms.insert("a".into(), transform_matrix_bits(inst_a));
        transforms.insert("b".into(), transform_matrix_bits(inst_b));
        transforms.insert("va".into(), transform_matrix_bits(vol_a));
        transforms.insert("vb".into(), transform_matrix_bits(vol_b));
        let centroid = |session: &PlaterSession, key: (usize, usize, usize), face: usize| {
            let obj = &session.project().objects()[key.0];
            let world = obj.instances()[key.1]
                .transform()
                .then(obj.volumes()[key.2].transform());
            let mesh = obj.volumes()[key.2].mesh();
            let mut sum = [0.0; 3];
            for &index in &mesh.triangles()[face] {
                let q = world.transform_point(mesh.vertices()[index as usize]);
                sum[0] += q.x;
                sum[1] += q.y;
                sum[2] += q.z;
            }
            ares_core::measure::Vec3::new(sum[0] / 3.0, sum[1] / 3.0, sum[2] / 3.0)
        };
        let p0 = centroid(&session, key_a, case.face_a);
        let p1 = centroid(&session, key_b, case.face_b);
        let mut value = case.value;
        let mut action_json = json!({
            "action": case.action,
            "same_object": case.same_object,
            "inst_a": "a",
            "inst_b": "b",
            "vol_a": "va",
            "vol_b": "vb",
            "face_a": case.face_a,
            "face_b": case.face_b,
            "value": value,
        });
        if let Some((axis, delta)) = case.point {
            value = (p1.0[axis] - p0.0[axis]) + delta;
            action_json["value"] = json!(value);
            action_json["axis"] = json!(axis);
            action_json["point_a"] = vec3_hex(p0);
            action_json["point_b"] = vec3_hex(p1);
        }
        let spec = json!({
            "name": format!("assemble-{}-{}", case.name, case.same_object),
            "vertices": vertices,
            "indices": indices,
            "transforms": transforms,
            "pairs": "none",
            "clicks": [],
            "actions": [action_json],
        });
        let dir = artifact_dir(root.as_deref());
        let probe = run_probe(&binary, &spec, &dir, &format!("assemble-{}", case.name));
        let _: Value = serde_json::from_str(
            &session
                .assemble_open(
                    &[0, 0, key_a.2 as u32, key_b.0 as u32, 0, key_b.2 as u32],
                    false,
                    SelectionMode::Instance,
                    SelectionFrame::Prepare,
                )
                .unwrap(),
        )
        .unwrap();
        if case.point.is_some() {
            session.assemble_set_mode(AssemblyMode::PointPoint);
        }
        let point_pick = case.point.is_some();
        let _: Value = serde_json::from_str(
            &session
                .measure_pick(key_a, case.face_a, p0, point_pick)
                .unwrap(),
        )
        .unwrap();
        let after: Value = if case.action == "set_xyz" {
            let _: Value = serde_json::from_str(
                &session
                    .measure_pick(key_b, case.face_b, p1, point_pick)
                    .unwrap(),
            )
            .unwrap();
            serde_json::from_str(
                &session
                    .assemble_set_xyz(case.point.unwrap().0, value)
                    .unwrap(),
            )
            .unwrap()
        } else {
            let _: Value =
                serde_json::from_str(&session.measure_pick(key_b, case.face_b, p1, false).unwrap())
                    .unwrap();
            serde_json::from_str(&session.assemble_action(case.action, value).unwrap()).unwrap()
        };
        let actual_inst = transform_matrix_bits(
            session.project().objects()[key_b.0].instances()[key_b.1].transform(),
        );
        let actual_vol = transform_matrix_bits(
            session.project().objects()[key_b.0].volumes()[key_b.2].transform(),
        );
        let a = &probe["actions"][0];
        assert_eq!(
            a["b_inst"],
            actual_inst,
            "b_inst mismatch for {} same={} ({})",
            case.name,
            case.same_object,
            dir.display()
        );
        assert_eq!(
            a["b_vol"],
            actual_vol,
            "b_vol mismatch for {} same={} ({})",
            case.name,
            case.same_object,
            dir.display()
        );
        assert_eq!(
            a["warnings"], after["warnings"],
            "warnings mismatch for {}",
            case.name
        );
    }
}
