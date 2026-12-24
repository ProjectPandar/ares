#![cfg(target_os = "linux")]
//! AMF grounding, arrangement and label allocation for third-party models.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    artifacts,
    case_support::{
        cli_inventory as inventory, cli_run as run, direct_stl_slice::normalized_gcode,
    },
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn fixture(prefix: &str) -> Option<(OrcaRunner, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

fn compare(runner: &OrcaRunner, root: &Path, args: Vec<OsString>) {
    let native = run(runner.bin(), root, "native", &args);
    let native_cwd = root.join("native/cwd");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &args);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(ares.status.code(), native.status.code(), "exit at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "inventory at {root:?}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap_or_default();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap_or_default();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "report at {root:?}"
    );
    let native_gcode = native_cwd.join("out/plate_1.gcode");
    if native_gcode.exists() {
        assert_eq!(
            normalized_gcode(&ares_cwd.join("out/plate_1.gcode")),
            normalized_gcode(&native_gcode),
            "G-code at {root:?}"
        );
    }
}

fn amf_args(
    root: &Path,
    (vendor, printer): (&str, &str),
    extra: &[&str],
    inputs: &[&Path],
) -> Vec<OsString> {
    let presets = crate::load_settings_cli::preset_files(root, vendor, printer);
    let settings = format!("{};{}", presets[0], presets[1]);
    let filament = &presets[2];
    let mut args: Vec<OsString> = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        filament,
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.extend(extra.iter().map(OsString::from));
    args.extend(inputs.iter().map(|path| path.as_os_str().to_owned()));
    args
}

#[test]
fn third_party_c_multi_amf_grounding_and_arrangement_matches_native() {
    let amf = crate::runner::repo_root().join("tests/parity/export-stl-direct/multi.amf");
    let stl = crate::runner::repo_root().join("tests/parity/stock-rectilinear/cube20.stl");
    let obj = crate::runner::repo_root().join("tests/parity/export-stl-direct/cube.obj");
    let cases: Vec<(&str, Vec<&str>, Vec<&Path>)> = vec![
        ("single-default", vec![], vec![&amf]),
        ("single-arranged", vec!["--arrange", "1"], vec![&amf]),
        ("single-raw", vec!["--arrange", "0"], vec![&amf]),
        ("stl-amf", vec![], vec![&stl, &amf]),
        ("amf-stl", vec!["--arrange", "1"], vec![&amf, &stl]),
        ("amf-obj", vec![], vec![&amf, &obj]),
    ];
    for (label, extra, inputs) in cases {
        let Some((runner, root)) = fixture(&format!("third-party-c-{label}-")) else {
            return;
        };
        let args = amf_args(
            &root,
            ("Creality", "Creality Ender-3 0.4 nozzle"),
            &extra,
            &inputs,
        );
        compare(&runner, &root, args);
    }
}

#[test]
fn third_party_c_multi_amf_label_ids_match_native() {
    let amf = crate::runner::repo_root().join("tests/parity/export-stl-direct/multi.amf");
    for (label, extra) in [("single", vec![]), ("arranged", vec!["--arrange", "1"])] {
        let Some((runner, root)) = fixture(&format!("third-party-c-x1c-{label}-")) else {
            return;
        };
        let args = amf_args(
            &root,
            ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
            &extra,
            &[&amf],
        );
        compare(&runner, &root, args);
    }
}
