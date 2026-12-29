//! Classic gap fill takes the inner wall filament when wall_loops > 1 (v2.5.5 8288976d).
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::OrcaRunner;

fn box_stl() -> Vec<u8> {
    let verts = [
        [0.0f32, 0.0, 0.0],
        [20.0, 0.0, 0.0],
        [20.0, 1.8, 0.0],
        [0.0, 1.8, 0.0],
        [0.0, 0.0, 5.0],
        [20.0, 0.0, 5.0],
        [20.0, 1.8, 5.0],
        [0.0, 1.8, 5.0],
    ];
    let faces = [
        [0, 3, 2],
        [0, 2, 1],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut out = vec![0u8; 80];
    out[..8].copy_from_slice(b"plate828");
    out.extend_from_slice(&(faces.len() as u32).to_le_bytes());
    for [a, b, c] in faces {
        let (va, vb, vc) = (verts[a], verts[b], verts[c]);
        let u = [vb[0] - va[0], vb[1] - va[1], vb[2] - va[2]];
        let v = [vc[0] - va[0], vc[1] - va[1], vc[2] - va[2]];
        let mut n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        for value in &mut n {
            *value /= len;
        }
        for value in n.into_iter().chain(va).chain(vb).chain(vc) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn feature_tools(gcode: &str) -> BTreeMap<String, BTreeSet<i32>> {
    let mut tools: BTreeMap<String, BTreeSet<i32>> = BTreeMap::new();
    let mut tool = 0;
    let mut feature: Option<String> = None;
    for line in gcode.lines() {
        if let Some(rest) = line.strip_prefix('T')
            && let Some(digits) = rest.split_whitespace().next()
            && let Ok(parsed) = digits.parse::<i32>()
        {
            tool = parsed;
            feature = None;
            continue;
        }
        if let Some(name) = line
            .strip_prefix(";TYPE:")
            .or_else(|| line.strip_prefix("; FEATURE: "))
        {
            feature = Some(name.trim().to_owned());
            continue;
        }
        if feature.is_some()
            && line.starts_with("G1")
            && line.contains(" E")
            && (line.contains(" X") || line.contains(" Y"))
        {
            tools
                .entry(feature.clone().unwrap())
                .or_default()
                .insert(tool);
        }
    }
    tools
}

fn run(bin: &Path, root: &Path, settings: &str, filaments: &str, model: &Path) -> String {
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .args([
            "--outputdir",
            "out",
            "--slice",
            "0",
            "--load-settings",
            settings,
            "--load-filaments",
            filaments,
        ])
        .arg(model)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read_to_string(cwd.join("out/plate_1.gcode")).unwrap()
}

#[test]
fn classic_gap_fill_uses_inner_wall_with_two_walls() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = crate::runner::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json");
    let base: serde_json::Value = serde_json::from_slice(
        &fs::read(repo.join("tests/parity/gap-fill-surface-filament/process.json")).unwrap(),
    )
    .unwrap();
    let filaments = ["Elegoo PLA @ECC.json", "Elegoo PLA Marble @ECC.json"]
        .map(|name| {
            profiles
                .join("Elegoo/filament/ECC")
                .join(name)
                .display()
                .to_string()
        })
        .join(";");
    for loops in ["2", "1"] {
        let root = tempfile::Builder::new()
            .prefix(&format!("gap-fill-wall-{loops}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let mut process = base.clone();
        for key in [
            "internal_solid_filament_id",
            "top_surface_filament_id",
            "bottom_surface_filament_id",
            "sparse_infill_filament_id",
            "inner_wall_filament_id",
        ] {
            process[key] = serde_json::json!("1");
        }
        process["outer_wall_filament_id"] = serde_json::json!("2");
        process["wall_loops"] = serde_json::json!(loops);
        process["wall_generator"] = serde_json::json!("classic");
        process["skirt_loops"] = serde_json::json!("0");
        process["brim_type"] = serde_json::json!("no_brim");
        process["enable_prime_tower"] = serde_json::json!("0");
        let process_path = root.join("process.json");
        fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
        let model = root.join("plate.stl");
        fs::write(&model, box_stl()).unwrap();
        let settings = format!("{};{}", machine.display(), process_path.display());
        let native = feature_tools(&run(
            runner.bin(),
            &root.join("native"),
            &settings,
            &filaments,
            &model,
        ));
        let ares = feature_tools(&run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &settings,
            &filaments,
            &model,
        ));
        for feature in ["Gap infill", "Outer wall", "Inner wall"] {
            assert_eq!(
                ares.get(feature),
                native.get(feature),
                "loops={loops} {feature} {root:?}"
            );
        }
        let expected_gap = if loops == "2" { 0 } else { 1 };
        assert_eq!(
            native.get("Gap infill"),
            Some(&BTreeSet::from([expected_gap])),
            "loops={loops} native gap infill {root:?}"
        );
        assert_eq!(
            native.get("Outer wall"),
            Some(&BTreeSet::from([1])),
            "loops={loops} native outer wall {root:?}"
        );
    }
}
