use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{
    super::{
        cli_no_check::run,
        direct_stl_slice::{inventory, normalized_gcode, normalized_report},
    },
    direct_stl_orient::{PAIR, tetrahedron_stl},
};
use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

#[test]
fn cli_direct_stl_automatic_brim_avoids_neighbor_footprints_like_native() {
    compare("auto", None, true);
}

#[test]
fn cli_direct_stl_no_brim_matches_native() {
    compare("none", Some(("no_brim", "0")), false);
}

#[test]
fn cli_direct_stl_explicit_outer_brim_matches_native() {
    compare("outer", Some(("outer_only", "3")), true);
}

fn compare(case: &str, brim: Option<(&str, &str)>, prints_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("direct-three-stl-brim-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    if let Some((kind, width)) = brim {
        let mut process: Value = serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
        process["brim_type"] = json!(kind);
        process["brim_width"] = json!(width);
        fs::write(&presets[1], serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    }
    let settings = presets[..2].join(";");
    let mut argv = vec![
        "--slice",
        "0",
        "--arrange",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &presets[2],
    ]
    .into_iter()
    .map(OsString::from)
    .collect::<Vec<_>>();
    let third = ("third.stl", [[0, 0, 0], [9, 0, 0], [1, 5, 0], [1, 1, 13]]);
    for &(name, vertices) in PAIR.iter().chain(std::iter::once(&third)) {
        let input = root.join(name);
        fs::write(&input, tetrahedron_stl(vertices)).unwrap();
        argv.push(input.into_os_string());
    }
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let (native_report, native_gcode) = slice(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native_gcode
            .split(|&byte| byte == b'\n')
            .any(|line| line == b";TYPE:Brim"),
        prints_brim,
        "unexpected Native brim output: {root:?}"
    );
    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares_report, native_report, "normalized report: {root:?}");
    assert!(
        ares_gcode == native_gcode,
        "complete ordered G-code differs: {root:?}"
    );
}

fn slice(binary: &Path, root: &Path, engine: &str, argv: &[OsString]) -> (Value, Vec<u8>) {
    let result = run(binary, root, engine, argv);
    assert_eq!(result.status.code(), Some(0), "{engine}: {root:?}");
    let out = root.join(engine).join("cwd/out");
    assert_eq!(
        inventory(&out),
        ["plate_1.gcode", "result.json"],
        "{engine}: {root:?}"
    );
    let report = normalized_report(&out);
    assert_eq!(report["return_code"], 0, "{engine}: {root:?}");
    (report, normalized_gcode(&out.join("plate_1.gcode")))
}
