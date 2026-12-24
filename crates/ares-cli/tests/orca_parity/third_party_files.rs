#![cfg(target_os = "linux")]
//! Direct CLI behavior on third-party files: input extension case, object
//! placeholders in start G-code, and orientation output.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use crate::case_support::direct_stl_slice::normalized_gcode;
use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const E3: &[u8] = include_bytes!("../../../../tests/parity/orca_cli_ender3.3mf");
const TWO_OBJECT: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const CUBE_OBJ: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.obj");

fn fixture(prefix: &str) -> Option<(OrcaRunner, PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

fn edit_3mf(input: &[u8], edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut edit = Some(edit);
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut config: serde_json::Value = serde_json::from_reader(&mut entry).unwrap();
            edit.take().unwrap()(&mut config);
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn edit_model_transform(input: &[u8], transform: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            let start = text.find("<item ").unwrap();
            let end = start + text[start..].find('>').unwrap() + 1;
            let item = &text[start..end];
            let from = item
                .split("transform=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            let text = text.replacen(from, transform, 1);
            bytes = text.into_bytes();
        }
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn compare_slice(runner: &OrcaRunner, root: &Path, args: Vec<OsString>) {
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

fn slice_args(input: &Path) -> Vec<OsString> {
    [
        "--slice",
        "0",
        "--outputdir",
        "out",
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect()
}

#[test]
fn third_party_e_uppercase_3mf_slice_matches_native() {
    for name in ["model.3MF", "model.3Mf"] {
        let Some((runner, root)) = fixture("third-party-e-slice-") else {
            return;
        };
        let input = root.join(name);
        fs::write(&input, E3).unwrap();
        compare_slice(&runner, &root, slice_args(&input));
    }
}

#[test]
fn third_party_e_uppercase_3mf_actions_match_native() {
    let Some((runner, root)) = fixture("third-party-e-actions-") else {
        return;
    };
    let input = root.join("model.3MF");
    fs::write(&input, E3).unwrap();
    for (label, args) in [
        ("info", vec!["--info"]),
        ("export-3mf", vec!["--export-3mf", "x.3mf"]),
        ("export-settings", vec!["--export-settings", "s.json"]),
    ] {
        let case = root.join(label);
        fs::create_dir_all(&case).unwrap();
        let mut argv: Vec<OsString> = args.into_iter().map(OsString::from).collect();
        argv.push(input.clone().into_os_string());
        let native = run(runner.bin(), &case, "native", &argv);
        let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &case, "ares", &argv);
        for (name, output) in [("native", &native), ("ares", &ares)] {
            assert_eq!(output.status.code(), Some(0), "{name} {label}");
            assert!(output.stderr.is_empty(), "{name} {label} stderr");
        }
        assert_eq!(ares.stdout, native.stdout, "stdout {label}");
        assert_eq!(
            inventory(&case.join("ares/cwd/out")),
            inventory(&case.join("native/cwd/out")),
            "inventory {label}"
        );
    }
}

#[test]
fn third_party_e_uppercase_mixed_inputs_match_native() {
    let Some((runner, root)) = fixture("third-party-e-multi-") else {
        return;
    };
    let model = root.join("model.3MF");
    let obj = root.join("cube.obj");
    fs::write(&model, E3).unwrap();
    fs::write(&obj, CUBE_OBJ).unwrap();
    let mut args = slice_args(&model);
    args.push(obj.into_os_string());
    compare_slice(&runner, &root, args);
}

#[test]
fn third_party_d_start_placeholders_match_native() {
    let Some((runner, root)) = fixture("third-party-d-placeholders-") else {
        return;
    };
    for (label, script) in [
        (
            "both",
            "G28 ;{num_instances[0]} {scale[0]} {input_filename_base}",
        ),
        ("num-vector", "G28 ;{num_instances[0]}"),
        ("num-scalar", "G28 ;{num_instances}"),
        ("scale-vector", "G28 ;{scale[0]}"),
    ] {
        let case = root.join(label);
        fs::create_dir_all(&case).unwrap();
        let input = case.join("model.3mf");
        fs::write(
            &input,
            edit_3mf(E3, |config| {
                config["machine_start_gcode"] = serde_json::Value::String(script.to_owned());
            }),
        )
        .unwrap();
        compare_slice(&runner, &case, slice_args(&input));
    }
}

#[test]
fn third_party_d_scale_scalar_error_matches_native() {
    let Some((runner, root)) = fixture("third-party-d-scalar-") else {
        return;
    };
    let input = root.join("model.3mf");
    fs::write(
        &input,
        edit_3mf(E3, |config| {
            config["machine_start_gcode"] =
                serde_json::Value::String("G28 ;{scale[0]} {scale}".to_owned());
        }),
    )
    .unwrap();
    let argv = slice_args(&input);
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(156));
    assert_eq!(ares.status.code(), native.status.code());
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    let native_report = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares_report = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report)
    );
}

#[test]
fn third_party_d_two_instances_match_native() {
    let Some((runner, root)) = fixture("third-party-d-two-") else {
        return;
    };
    let input = root.join("model.3mf");
    fs::write(
        &input,
        edit_3mf(TWO_OBJECT, |config| {
            config["machine_start_gcode"] =
                serde_json::Value::String("G28 ;{num_instances[0]} {scale[0]}".to_owned());
        }),
    )
    .unwrap();
    compare_slice(&runner, &root, slice_args(&input));
}

#[test]
fn third_party_d_scaled_and_mirrored_instances_match_native() {
    for (label, transform) in [
        ("scaled", "2 0 0 0 2 0 0 0 2 110 110 10"),
        (
            "fractional",
            "1.23456789 0 0 0 1.23456789 0 0 0 1.23456789 100 100 6.17283945",
        ),
        ("mirrored", "-1 0 0 0 1 0 0 0 1 110 110 5"),
    ] {
        let Some((runner, root)) = fixture("third-party-d-transform-") else {
            return;
        };
        let input = root.join("model.3mf");
        let edited = edit_3mf(E3, |config| {
            config["machine_start_gcode"] =
                serde_json::Value::String("G28 ;{num_instances[0]} {scale[0]}".to_owned());
        });
        fs::write(&input, edit_model_transform(&edited, transform)).unwrap();
        let argv = slice_args(&input);
        compare_slice(&runner, &root, argv);
        assert!(
            root.join("native/cwd/out/plate_1.gcode").exists(),
            "{label}"
        );
    }
}
