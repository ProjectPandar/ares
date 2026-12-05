use std::{collections::BTreeSet, ffi::OsString, fs, path::Path};

use super::super::{
    cli_no_check::{gcode, run},
    direct_stl_slice::{inventory, square_stl},
};
use crate::{artifacts, native_environment, runner::OrcaRunner};

#[test]
fn stock_a1_mini_single_stl_matches_native_gcode() {
    compare(&[("cube20.stl", [-10.0, -10.0], 20.0)], false);
}

#[test]
fn stock_a1_mini_two_stls_keep_merged_labels() {
    compare(
        &[
            ("left.stl", [48.0, 78.0], 4.0),
            ("right.stl", [110.0, 78.0], 4.0),
        ],
        true,
    );
}

fn compare(inputs: &[(&str, [f32; 2], f32)], keep_pose: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("stock A1 mini STL label comparison requires Native");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("stock-a1-mini-labels-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let vendor = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = vendor.join("machine/Bambu Lab A1 mini 0.4 nozzle.json");
    let process = vendor.join("process/0.20mm Standard @BBL A1M.json");
    let filament = vendor.join("filament/Bambu PLA Basic @BBL A1M.json");
    let mut argv = ["--slice", "1", "--outputdir", "out", "--load-settings"]
        .map(OsString::from)
        .to_vec();
    argv.push(format!("{};{}", machine.display(), process.display()).into());
    argv.extend(["--load-filaments".into(), filament.into_os_string()]);
    if keep_pose {
        argv.extend(["--arrange", "0"].map(OsString::from));
    }
    for &(name, corner, height) in inputs {
        let path = root.join(name);
        fs::write(&path, square_stl(corner, 20.0, height)).unwrap();
        argv.push(path.into_os_string());
    }
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let slice = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &argv);
        assert_eq!(output.status.code(), Some(0), "{engine} exit at {root:?}");
        let cwd = root.join(engine).join("cwd");
        assert_eq!(
            inventory(&cwd.join("out")),
            ["plate_1.gcode", "result.json"]
        );
        gcode(&cwd) // Strip only the differing generator banner.
    };
    let native = slice(runner.bin(), "native");
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let native_labels = model_labels(&native);
    let distinct: BTreeSet<_> = native_labels.split(',').collect();
    assert_eq!(distinct.len(), inputs.len(), "Native labels at {root:?}");
    assert!(!distinct.contains(""), "empty Native label at {root:?}");
    assert!(
        ares == native,
        "whole-file G-code differs at {root:?}: Native labels {native_labels}, Ares labels {}",
        model_labels(&ares)
    );
}

fn model_labels(gcode: &[u8]) -> &str {
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("; model label id: "))
        .expect("BBL G-code contains the model label header")
}
