use std::fs;
use std::process::Command;

use ares_core::{ClippingPlane, SectionCutOptions, cut_section_mesh};
use serde_json::Value;

use crate::native_environment;

#[test]
fn section_cut_probe_matches_original_and_core() {
    let Some(binary) = native_environment::binary("ARES_ORCA_SECTION_CUT_BIN") else {
        return;
    };
    let text = include_str!("../../../ares-core/tests/fixtures/section-cut/cases.json");
    let spec: Value = serde_json::from_str(text).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cases.json");
    fs::write(&path, text).unwrap();
    let output = Command::new(&binary).arg(&path).output().unwrap();
    assert!(
        output.status.success(),
        "section-cut failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines = String::from_utf8(output.stdout).unwrap();
    let probe: Vec<Value> = lines
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let mut failures = Vec::new();
    for (case, expected) in spec["cases"].as_array().unwrap().iter().zip(probe.iter()) {
        let name = case["name"].as_str().unwrap();
        let vertices: Vec<[f32; 3]> = case["vertices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                [
                    v[0].as_f64().unwrap() as f32,
                    v[1].as_f64().unwrap() as f32,
                    v[2].as_f64().unwrap() as f32,
                ]
            })
            .collect();
        let triangles: Vec<[u32; 3]> = case["triangles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                [
                    t[0].as_u64().unwrap() as u32,
                    t[1].as_u64().unwrap() as u32,
                    t[2].as_u64().unwrap() as u32,
                ]
            })
            .collect();
        let mut matrix = [[0.0_f64; 4]; 4];
        for r in 0..4 {
            for c in 0..4 {
                matrix[r][c] = case["matrix"][r * 4 + c].as_f64().unwrap();
            }
        }
        let normal = [
            case["plane"]["normal"][0].as_f64().unwrap(),
            case["plane"]["normal"][1].as_f64().unwrap(),
            case["plane"]["normal"][2].as_f64().unwrap(),
        ];
        let plane = ClippingPlane::new(normal, case["plane"]["offset"].as_f64().unwrap()).unwrap();
        let limiting = if case["limiting"].is_null() {
            None
        } else {
            let l = &case["limiting"];
            Some(
                ClippingPlane::new(
                    [
                        l["normal"][0].as_f64().unwrap(),
                        l["normal"][1].as_f64().unwrap(),
                        l["normal"][2].as_f64().unwrap(),
                    ],
                    l["offset"].as_f64().unwrap(),
                )
                .unwrap(),
            )
        };
        let actual = cut_section_mesh(
            &vertices,
            &triangles,
            matrix,
            plane,
            SectionCutOptions {
                limiting_plane: limiting,
                fill: true,
                contour_width: 0.0,
            },
        )
        .unwrap();
        let mut diffs = Vec::new();
        let exp_islands = expected["islands"].as_array().unwrap();
        if actual.islands.len() != exp_islands.len() {
            diffs.push(format!(
                "islands {} != {}",
                actual.islands.len(),
                exp_islands.len()
            ));
        }
        for (i, (a, e)) in actual.islands.iter().zip(exp_islands.iter()).enumerate() {
            let ec: Vec<[i64; 2]> = e["contour"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| [p[0].as_i64().unwrap(), p[1].as_i64().unwrap()])
                .collect();
            let ac: Vec<[i64; 2]> = a
                .outline
                .iter()
                .map(|p| [(p[0] / 1e-6).round() as i64, (p[1] / 1e-6).round() as i64])
                .collect();
            if ac != ec {
                diffs.push(format!("island {i} contour"));
            }
            let eh: Vec<Vec<[i64; 2]>> = e["holes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| {
                    h.as_array()
                        .unwrap()
                        .iter()
                        .map(|p| [p[0].as_i64().unwrap(), p[1].as_i64().unwrap()])
                        .collect()
                })
                .collect();
            let ah: Vec<Vec<[i64; 2]>> = a
                .holes
                .iter()
                .map(|h| {
                    h.iter()
                        .map(|p| [(p[0] / 1e-6).round() as i64, (p[1] / 1e-6).round() as i64])
                        .collect()
                })
                .collect();
            if ah != eh {
                diffs.push(format!("island {i} holes"));
            }
            let et: Vec<[f32; 3]> = e["triangles"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    [
                        p[0].as_f64().unwrap() as f32,
                        p[1].as_f64().unwrap() as f32,
                        p[2].as_f64().unwrap() as f32,
                    ]
                })
                .collect();
            let at: Vec<[f32; 3]> = a.triangles.iter().flat_map(|t| *t).collect();
            if at != et {
                diffs.push(format!("island {i} triangles {} != {}", at.len(), et.len()));
            }
        }
        let em: Vec<f64> = expected["matrix"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let am: Vec<f64> = (0..4)
            .flat_map(|r| (0..4).map(move |c| actual.matrix[r][c]))
            .collect();
        if am != em {
            diffs.push("matrix".into());
        }
        if diffs.is_empty() {
            println!("{name}: ok");
        } else {
            let line = format!("{name}: {}", diffs.join(", "));
            println!("{line}");
            failures.push(line);
        }
    }
    assert!(
        failures.is_empty(),
        "section cut differences:\n{}",
        failures.join("\n")
    );
}
