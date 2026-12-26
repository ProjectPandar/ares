use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

use super::normalized_gcode;
use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

#[path = "amf_import/fixture.rs"]
mod fixture;
#[path = "amf_import/label_ids.rs"]
mod label_ids;

fn case_root(case: &str) -> (OrcaRunner, PathBuf, String, String) {
    let runner = OrcaRunner::from_env().unwrap().expect("ARES_ORCA_BIN");
    let root = tempfile::Builder::new()
        .prefix(&format!("amf-import-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    (runner, root, settings, filaments)
}

fn slice_argv(root: &Path, (settings, filaments): (&str, &str), filename: &str) -> Vec<OsString> {
    let input = root.join(filename);
    [
        "--slice",
        "0",
        "--arrange",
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

fn slice_outputs_match(runner: &OrcaRunner, root: &Path, argv: &[OsString], inch_comments: bool) {
    let native = run(runner.bin(), root, "native", argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        inventory(&native_cwd),
        ["out/", "out/plate_1.gcode", "out/result.json"],
        "{root:?}"
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    let native_gcode = normalized_gcode(&native_cwd.join("out/plate_1.gcode"));
    let ares_gcode = normalized_gcode(&ares_cwd.join("out/plate_1.gcode"));
    let expected = if inch_comments {
        normalize_inch_comments(native_gcode)
    } else {
        native_gcode
    };
    assert_eq!(
        ares_gcode, expected,
        "normalized G-code differs at {root:?}"
    );
}

fn normalize_inch_comments(bytes: Vec<u8>) -> Vec<u8> {
    let text = String::from_utf8(bytes).unwrap();
    let mut different_settings = 0;
    let mut upward_machine = 0;
    let mut compared = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        match line {
            "; different_settings_to_system = enable_prime_tower;;\n" => {
                different_settings += 1;
                compared.push_str("; different_settings_to_system = ;;\n");
            }
            "; upward_compatible_machine = \n" => upward_machine += 1,
            _ => compared.push_str(line),
        }
    }
    assert_eq!(
        (different_settings, upward_machine),
        (1, 1),
        "documented AMF inch comment deltas changed"
    );
    compared.into_bytes()
}

fn compare_output_files(native_cwd: &Path, ares_cwd: &Path, root: &Path) {
    assert_eq!(inventory(ares_cwd), inventory(native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "diagnostic log differs at {root:?}"
    );
}

fn compare_slice(case: &str, filename: &str, input: &[u8], inch_comments: bool) {
    let (runner, root, settings, filaments) = case_root(case);
    fs::write(root.join(filename), input).unwrap();
    let argv = slice_argv(&root, (&settings, &filaments), filename);
    slice_outputs_match(&runner, &root, &argv, inch_comments);
}

fn compare_load_failure(case: &str, filename: &str, input: &[u8]) {
    let (runner, root, settings, filaments) = case_root(case);
    fs::write(root.join(filename), input).unwrap();
    let argv = slice_argv(&root, (&settings, &filaments), filename);
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(250), "Native exit at {root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    compare_output_files(&root.join("native/cwd"), &root.join("ares/cwd"), &root);
}

#[test]
fn amf_xml_and_zip_slices_match_native_gcode() {
    compare_slice("plain", "cube.amf", &fixture::plain(), false);
    compare_slice(
        "named",
        "cube_named.amf",
        &fixture::document("millimeter", &[("0", Some("Probe Cube"), [0.0; 3])], &[]),
        false,
    );
    compare_slice(
        "multi",
        "cube_multi.amf",
        &fixture::document(
            "millimeter",
            &[
                ("0", Some("One"), [0.0; 3]),
                ("1", Some("Two"), [30.0, 0.0, 0.0]),
            ],
            &[],
        ),
        false,
    );
    compare_slice(
        "constellation",
        "cube_constellation.amf",
        &fixture::document(
            "millimeter",
            &[("0", None, [0.0; 3])],
            &[
                (
                    "0",
                    "<deltax>0</deltax><deltay>0</deltay><deltaz>0</deltaz>",
                ),
                (
                    "0",
                    "<deltax>30</deltax><deltay>0</deltay><deltaz>0</deltaz>",
                ),
            ],
        ),
        false,
    );
    compare_slice(
        "zip",
        "cube_zip.amf",
        &fixture::zipped(&fixture::plain()),
        false,
    );
}

#[test]
fn amf_inch_slices_match_native_toolpaths() {
    compare_slice(
        "inch",
        "cube_inch.amf",
        &fixture::document("inch", &[("0", None, [0.0; 3])], &[]),
        true,
    );
}

#[test]
fn amf_constellation_transforms_match_native_gcode() {
    compare_slice(
        "scale-mirror",
        "cube_scale_mirror.amf",
        &fixture::document(
            "millimeter",
            &[("0", None, [0.0; 3])],
            &[(
                "0",
                "<deltax>200</deltax><scalex>1.5</scalex><mirrorx>-1</mirrorx>",
            )],
        ),
        false,
    );
    compare_slice(
        "rotation",
        "cube_rotation.amf",
        &fixture::document(
            "millimeter",
            &[("0", None, [0.0, -190.0, 0.0])],
            &[(
                "0",
                "<deltax>5</deltax><deltay>10</deltay><rz>1.5707964</rz>",
            )],
        ),
        false,
    );
    compare_slice(
        "printable-only-instance",
        "cube_printable_only.amf",
        &fixture::document(
            "millimeter",
            &[("0", None, [0.0; 3])],
            &[
                ("0", "<deltax>30</deltax>"),
                ("0", "<printable>1</printable>"),
            ],
        ),
        false,
    );
}

#[test]
fn malformed_amf_matches_native_load_failure() {
    compare_load_failure(
        "empty-volume",
        "empty.amf",
        b"<amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices></vertices><volume></volume></mesh></object></amf>",
    );
    compare_load_failure(
        "malformed-triangle",
        "malformed.amf",
        b"<amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices><vertex><coordinates><x>0</x></coordinates></vertex></vertices><volume><triangle><v1>0</v1><v2>5</v2><v3>1</v3></triangle></volume></mesh></object></amf>",
    );
    compare_load_failure(
        "broken-xml",
        "brokenxml.amf",
        b"<amf><object id=\"0\"><mesh>",
    );
    compare_load_failure(
        "empty-model",
        "empty_model.amf",
        b"<amf unit=\"millimeter\"></amf>",
    );
}

#[test]
fn amf_xml_extension_matches_native_rejection() {
    let (runner, root, settings, filaments) = case_root("xml-extension");
    fs::write(root.join("cube_xml.amf.xml"), fixture::plain()).unwrap();
    let argv = slice_argv(&root, (&settings, &filaments), "cube_xml.amf.xml");
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), ares.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert!(!native.status.success(), "{root:?}");
    compare_output_files(&root.join("native/cwd"), &root.join("ares/cwd"), &root);
}

#[test]
fn amf_assemble_list_matches_native_rejection() {
    let (runner, root, settings, filaments) = case_root("assemble-list");
    let list = serde_json::to_vec(&json!({
        "plates": [{
            "plate_name": "p1",
            "need_arrange": false,
            "objects": [{"path": "cube.amf", "count": 1, "filaments": [1]}],
        }],
    }))
    .unwrap();
    let stage = || {
        let cwd = root.join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("cube.amf"), fixture::plain()).unwrap();
        fs::write(cwd.join("list.json"), &list).unwrap();
    };
    let args: Vec<OsString> = [
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-assemble-list",
        "list.json",
        "--slice",
        "0",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    stage();
    let native = run(runner.bin(), &root, "native", &args);
    stage();

    let ares_args: Vec<OsString> = [
        "slice",
        "-o",
        "out/plate_1.gcode",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-assemble-list",
        "list.json",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &ares_args,
    );
    assert_eq!(native.status.code(), Some(254), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    compare_output_files(&root.join("native/cwd"), &root.join("ares/cwd"), &root);
}
