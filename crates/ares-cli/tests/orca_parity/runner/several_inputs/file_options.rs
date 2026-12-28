//! Saved-first project with extra models, BBL filament slots, and empty plate admission.
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const S: &[u8] =
    include_bytes!("../../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const E3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const TP: &[u8] =
    include_bytes!("../../../../../../tests/parity/validation/print-bed-two-plates.3mf");
const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const OBJ: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.obj");

fn run_case(name: &str, files: &[(&str, &[u8])], extra: &[String]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("several-inputs-group4-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|(name, bytes)| {
            let path = inputs.join(name);
            fs::write(&path, bytes).unwrap();
            path
        })
        .collect();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let refs_args = extra.iter().map(String::as_str).collect::<Vec<_>>();
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        (name, "slice", "native"),
        &refs_args,
        &refs,
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        (name, "slice", "ares"),
        &refs_args,
        &refs,
    );
    assert_eq!(native, ares, "case {name} at {:?}", root);
}

#[test]
fn saved_first_extra_models_and_empty_plate_match_native() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let en = [
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            p.join("Creality/machine/Creality Ender-3 0.4 nozzle.json")
                .display(),
            p.join("Creality/process/0.20mm Standard @Creality Ender3 0.4.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        p.join("Creality/filament/CR-PLA @CR-10-all.json")
            .display()
            .to_string(),
    ];
    let plain_slice = [
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    run_case("s_stl", &[("s.3mf", S), ("a.stl", STL)], &plain_slice);
    run_case(
        "saved_slice1",
        &[("s.3mf", S), ("a.stl", STL)],
        &[
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ],
    );
    run_case("bbl_obj", &[("e3.3mf", E3), ("a.obj", OBJ)], &en);
    let pc = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility");
    let empty_plate = [
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            pc.join("machine.json").display(),
            pc.join("process.json").display()
        ),
        "--load-filaments".to_owned(),
        pc.join("filament.json").display().to_string(),
    ];
    run_case("empty_plate", &[("tp.3mf", TP)], &empty_plate);
    run_case(
        "empty_plate_stl",
        &[("tp.3mf", TP), ("a.stl", STL)],
        &empty_plate,
    );
}
