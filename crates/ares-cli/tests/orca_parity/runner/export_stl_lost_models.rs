#![cfg(target_os = "linux")]
//! `--export-stl(s)` with several admitted STL inputs must export every model
//! (`OrcaSlicer.cpp:8332` loops over `m_models`).
use std::{fs, path::Path};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const A: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");
const B: &[u8] = include_bytes!("../../../../../tests/parity/cube08.stl");

#[test]
fn export_stl_routes_keep_every_admitted_stl_model() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("export-stl-lost-models-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs_dir = root.join("in");
    fs::create_dir(&inputs_dir).unwrap();
    let a = inputs_dir.join("a.stl");
    let b = inputs_dir.join("b.stl");
    fs::write(&a, A).unwrap();
    fs::write(&b, B).unwrap();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let pc = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        pc.join("machine.json").display(),
        pc.join("process.json").display()
    );
    let filament = pc.join("filament.json").display().to_string();
    let presets = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    let routes: Vec<(&str, Vec<&str>)> = vec![
        ("export_stl", vec!["--export-stl", "--outputdir", "out"]),
        ("export_stls", vec!["--export-stls", "out"]),
        (
            "presets",
            [presets.as_slice(), &["--export-stl", "--outputdir", "out"]].concat(),
        ),
        (
            "arrange1",
            vec!["--arrange", "1", "--export-stl", "--outputdir", "out"],
        ),
        (
            "presets_arrange1",
            [
                presets.as_slice(),
                &["--arrange", "1", "--export-stl", "--outputdir", "out"],
            ]
            .concat(),
        ),
    ];
    for (route, args) in routes {
        let native = observe_inputs(
            runner.bin(),
            (&root, &job),
            ("a_b", route, "native"),
            &args,
            &[&a, &b],
        );
        let ares = observe_inputs(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            ("a_b", route, "ares"),
            &args,
            &[&a, &b],
        );
        assert_eq!(native, ares, "route {route} at {:?}", root);
    }
}
