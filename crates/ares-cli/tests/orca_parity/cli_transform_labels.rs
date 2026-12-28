#![cfg(target_os = "linux")]

use std::fs;

use super::transform_assemble::args;
use super::transform_convert_unit::{
    Case, compare_cases, compare_cases_ignoring_orientation_stdout_native_rerun,
};
use super::transform_fixtures::{
    box_dims, icosphere_stl, plain_two_object_last_two_volumes_3mf, prism_stl,
};

#[test]
fn assemble_object_label_ids_match_native_printer_output() {
    let root = tempfile::Builder::new()
        .prefix("assemble-label-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let repo = crate::runner::repo_root();
    let preset = repo.join("tests/parity/direct-stl-process-compatibility");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(preset.join("machine.json")).unwrap()).unwrap();
    machine["printer_model"] = serde_json::json!("Bambu Lab X1 Carbon");
    machine["printer_settings_id"] = serde_json::json!("Bambu Lab X1 Carbon 0.4 nozzle");
    fs::write(
        root.join("machine.json"),
        serde_json::to_vec(&machine).unwrap(),
    )
    .unwrap();
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(preset.join("process.json")).unwrap()).unwrap();
    process["gcode_label_objects"] = serde_json::json!("1");
    fs::write(
        root.join("process.json"),
        serde_json::to_vec(&process).unwrap(),
    )
    .unwrap();
    let filament = root.join("filament.json");
    fs::write(&filament, fs::read(preset.join("filament.json")).unwrap()).unwrap();
    let presets = args(&[
        "--load-settings",
        &format!(
            "{};{}",
            root.join("machine.json").display(),
            root.join("process.json").display()
        ),
        "--load-filaments",
        &filament.display().to_string(),
    ]);
    let big = box_dims(12.0, 8.0, 20.0);
    let saved = fs::read(repo.join("tests/parity/interface-shells/two-region-prism.3mf")).unwrap();
    let obj = fs::read(repo.join("tests/parity/export-stl-direct/cube.obj")).unwrap();
    let mut cases = Vec::new();
    for (name, action, inputs) in [
        (
            "labels-three-stl",
            "--slice 0 --assemble",
            vec![
                ("big1.stl".to_owned(), big.clone()),
                ("big2.stl".to_owned(), big.clone()),
                ("big3.stl".to_owned(), big.clone()),
            ],
        ),
        (
            "labels-plain-last-two-volumes",
            "--slice 0 --assemble",
            vec![(
                "twoparts.3mf".to_owned(),
                plain_two_object_last_two_volumes_3mf(),
            )],
        ),
        (
            "labels-obj",
            "--slice 0 --assemble",
            vec![("cube.obj".to_owned(), obj)],
        ),
        (
            "labels-saved",
            "--slice 0 --assemble",
            vec![("saved.3mf".to_owned(), saved.clone())],
        ),
        (
            "labels-saved-plus-stl",
            "--slice 0 --assemble",
            vec![
                ("saved.3mf".to_owned(), saved),
                ("big.stl".to_owned(), big.clone()),
            ],
        ),
        (
            "labels-scale-then-assemble",
            "--slice 0 --scale 2 --assemble",
            vec![("big.stl".to_owned(), big.clone())],
        ),
        (
            "labels-clone-refusal",
            "--slice 0 --assemble --clone-objects 2",
            vec![("big.stl".to_owned(), big.clone())],
        ),
        (
            "labels-repetitions-refusal",
            "--slice 1 --repetitions 2 --assemble",
            vec![("big.stl".to_owned(), big)],
        ),
    ] {
        let mut case_args: Vec<String> = action.split_whitespace().map(str::to_owned).collect();
        case_args.extend(presets.clone());
        cases.push(Case {
            name: name.to_owned(),
            args: case_args,
            inputs,
            presets: false,
        });
    }
    compare_cases(&cases);
}

#[test]
fn transform_orientation_candidates_with_equal_area_faces_match_native() {
    let prism = prism_stl(24, 12.0, 20.0);
    let sphere = icosphere_stl(10.0);
    let cases: Vec<Case> = [
        ("prism-24", prism),
        ("sphere-icosahedron-subdivision", sphere),
    ]
    .into_iter()
    .map(|(name, bytes)| Case {
        name: name.to_owned(),
        args: args(&["--orient", "1", "--export-stl"]),
        inputs: vec![(format!("{name}.stl"), bytes)],
        presets: true,
    })
    .collect();
    compare_cases_ignoring_orientation_stdout_native_rerun(&cases);
}
