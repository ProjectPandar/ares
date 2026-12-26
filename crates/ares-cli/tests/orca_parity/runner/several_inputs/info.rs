//! `--info` prints every admitted positional model (`OrcaSlicer.cpp:6335-6340`).
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const OBJ: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.obj");
const AMF: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.amf");
const DRC: &[u8] = include_bytes!("../../../../../../tests/parity/drc/cube_sequential.drc");

#[test]
fn info_accepts_mixed_positional_formats() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("several-inputs-info-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let paths = [("a.obj", OBJ), ("b.amf", AMF), ("c.drc", DRC)].map(|(name, bytes)| {
        let path = inputs.join(name);
        fs::write(&path, bytes).unwrap();
        path
    });
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let native = observe_inputs(
        runner.bin(),
        (&root, &job),
        ("info", "info", "native"),
        &["--info"],
        &refs,
    );
    let ares = observe_inputs(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        (&root, &job),
        ("info", "info", "ares"),
        &["--info"],
        &refs,
    );
    assert_eq!(native, ares, "at {:?}", root);
}
