use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    load_settings_cli::preset_files,
    runner::OrcaRunner,
};

const ASSIMP_REASON: &str = "Assimp import pipeline is not ported; byte-exact geometry requires Triangulate, PreTransformVertices, SortByPType, and vertex merge/compaction";
const SVG_REASON: &str = "NanoSVG/Clipper/OCCT import pipeline is not ported; byte-exact geometry requires NanoSVG curve flattening, Clipper offset/union, and OCCT prism tessellation";

fn case_root(case: &str) -> (OrcaRunner, PathBuf, String, String) {
    let runner = OrcaRunner::from_env().unwrap().expect("ARES_ORCA_BIN");
    let root = tempfile::Builder::new()
        .prefix(&format!("unported-import-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    (runner, root, settings, filaments)
}

fn copy_fixtures(root: &Path, names: &[&str]) {
    let source = crate::runner::repo_root().join("tests/parity/unported-import");
    for name in names {
        fs::copy(source.join(name), root.join(name)).unwrap();
    }
}

fn slice_argv(root: &Path, (settings, filaments): (&str, &str), filename: &str) -> Vec<OsString> {
    let input = root.join(filename);
    [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        settings,
        "--load-filaments",
        filaments,
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect()
}

fn assert_unported(case: &str, input: &str, fixture_names: &[&str], extension: &str, reason: &str) {
    let (runner, root, settings, filaments) = case_root(case);
    copy_fixtures(&root, fixture_names);
    let argv = slice_argv(&root, (&settings, &filaments), input);
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native does not accept .{extension} at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        inventory(&native_cwd),
        ["out/", "out/plate_1.gcode", "out/result.json"],
        "{root:?}"
    );
    assert!(
        !fs::read(native_cwd.join("out/plate_1.gcode"))
            .unwrap()
            .is_empty(),
        "{root:?}"
    );
    let native_report: Value =
        serde_json::from_slice(&fs::read(native_cwd.join("out/result.json")).unwrap()).unwrap();
    assert_eq!(native_report["return_code"], 0, "{root:?}");

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), Some(1), "{root:?}");
    assert!(ares.stdout.is_empty(), "{root:?}");
    assert_eq!(
        String::from_utf8(ares.stderr).unwrap(),
        format!("Error: unsupported model format .{extension}: {reason}\n"),
        "{root:?}"
    );
    assert_eq!(inventory(&ares_cwd), ["out/"], "{root:?}");
}

#[test]
fn glb_refusal_matches_documented_shape_after_native_acceptance() {
    assert_unported("glb", "Box.glb", &["Box.glb"], "glb", ASSIMP_REASON);
}

#[test]
fn gltf_refusal_matches_documented_shape_after_native_acceptance() {
    assert_unported(
        "gltf",
        "Box.gltf",
        &["Box.gltf", "Box0.bin"],
        "gltf",
        ASSIMP_REASON,
    );
}

#[test]
fn fbx_refusal_matches_documented_shape_after_native_acceptance() {
    assert_unported(
        "fbx",
        "cube_with_2UVs.fbx",
        &["cube_with_2UVs.fbx"],
        "fbx",
        ASSIMP_REASON,
    );
}

#[test]
fn svg_refusal_matches_documented_shape_after_native_acceptance() {
    assert_unported("svg", "add.svg", &["add.svg"], "svg", SVG_REASON);
}
