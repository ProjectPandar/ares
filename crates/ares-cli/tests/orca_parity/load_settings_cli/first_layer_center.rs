use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    artifacts, golden,
    runner::{OrcaRunner, repo_root, stages},
};

const CENTER_MARKER: &str = "; first layer center X=";

#[derive(Clone, Copy)]
enum Case {
    AutoBrim,
    NoBrim,
    SupportOff,
}

#[test]
fn a1_first_layer_center_includes_auto_brim_support() {
    compare(Case::AutoBrim, "auto-brim");
}

#[test]
fn a1_first_layer_center_excludes_support_without_brim() {
    compare(Case::NoBrim, "no-brim");
}

#[test]
fn a1_first_layer_center_matches_without_support() {
    compare(Case::SupportOff, "no-support");
}

fn compare(case: Case, label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("a1-first-layer-center-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let [machine, process, filament] = stage_presets(&root, case);
    let model = root.join("overhang.stl");
    fs::write(&model, overhang_stl()).unwrap();
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        filament.to_str().unwrap(),
        model.to_str().unwrap(),
    ];

    let [native, ares] = [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(side, bin)| {
        let work = root.join(side);
        fs::create_dir_all(work.join("out")).unwrap();
        stages::run_exact_with_env(
            bin,
            argv.map(str::to_owned),
            &[],
            stages::Stage::Slice,
            &work,
        )
        .unwrap_or_else(|error| panic!("{side} failed at {work:?}: {error}"));
        let bytes = fs::read(work.join("out/plate_1.gcode")).unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        assert_eq!(
            text.lines().any(|line| line == "; FEATURE: Support"),
            !matches!(case, Case::SupportOff),
            "unexpected support in {side} at {root:?}"
        );
        assert!(
            text.lines().any(|line| line.starts_with(CENTER_MARKER)),
            "missing time-lapse center in {side} at {root:?}"
        );
        super::banner_normalized(&bytes)
    });
    if let Some(difference) = golden::first_difference(&native, &ares) {
        panic!("{difference}\n{root:?}");
    }
}

fn stage_presets(root: &Path, case: Case) -> [PathBuf; 3] {
    let source = repo_root().join("OrcaSlicer/resources/profiles");
    let profiles = root.join("profiles");
    fs::create_dir(&profiles).unwrap();
    for vendor in ["BBL", "OrcaFilamentLibrary"] {
        let manifest = format!("{vendor}.json");
        fs::copy(source.join(&manifest), profiles.join(&manifest)).unwrap();
        copy_tree(&source.join(vendor), &profiles.join(vendor));
    }
    let bbl = profiles.join("BBL");
    let machine = bbl.join("machine/Bambu Lab A1 0.4 nozzle.json");
    let process = bbl.join("process/0.20mm Standard @BBL A1.json");
    let filament = bbl.join("filament/Bambu PLA Basic @BBL A1.json");
    let template = bbl.join("machine/Bambu Lab A1 0.4 nozzle template time_lapse_gcode.json");
    edit_preset(&process, |config| {
        config["enable_support"] = json!(if matches!(case, Case::SupportOff) {
            "0"
        } else {
            "1"
        });
        config["support_type"] = json!("normal(auto)");
        if matches!(case, Case::NoBrim) {
            config["brim_type"] = json!("no_brim");
        }
    });
    edit_preset(&template, |config| {
        config["time_lapse_gcode"] = json!(format!(
            "{CENTER_MARKER}{{first_layer_center_no_wipe_tower[0]}} Y={{first_layer_center_no_wipe_tower[1]}}\n"
        ));
    });
    [machine, process, filament]
}

fn copy_tree(source: &Path, destination: &Path) {
    fs::create_dir(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let dest = destination.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

fn edit_preset(path: &Path, edit: impl FnOnce(&mut Value)) {
    let mut document = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    edit(&mut document);
    fs::write(path, serde_json::to_vec(&document).unwrap()).unwrap();
}

fn overhang_stl() -> Vec<u8> {
    // Extrude an L profile in YZ, with a 4 mm cantilever beyond the stem.
    let profile = [
        [-6.0_f32, 0.0],
        [0.0, 0.0],
        [0.0, 0.8],
        [4.0, 0.8],
        [4.0, 1.2],
        [-6.0, 1.2],
    ];
    let mut triangles = vec![[2, 1, 0], [5, 2, 0], [4, 3, 2], [5, 4, 2]];
    triangles.extend([[6, 7, 8], [6, 8, 11], [8, 9, 10], [8, 10, 11]]);
    for i in 0..6 {
        let j = (i + 1) % 6;
        triangles.extend([[i, j, j + 6], [i, j + 6, i + 6]]);
    }
    let mut bytes = vec![0; 80];
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        bytes.extend_from_slice(&[0; 12]);
        for vertex in triangle {
            let [y, z] = profile[vertex % 6];
            let x = if vertex < 6 { 0.0_f32 } else { 4.0 };
            bytes.extend([x, y, z].into_iter().flat_map(f32::to_le_bytes));
        }
        bytes.extend_from_slice(&[0; 2]);
    }
    bytes
}
