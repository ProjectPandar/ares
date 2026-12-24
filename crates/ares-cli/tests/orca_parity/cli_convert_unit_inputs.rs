//! `OrcaSlicer.cpp:4961-4972` `--convert-unit` over OBJ, plain 3MF and
//! multiple positional inputs.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only, load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const FIXTURES: &[(&str, &[u8])] = &[
    (
        "inch.obj",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/inch.obj"),
    ),
    (
        "meter.obj",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/meter.obj"),
    ),
    (
        "cube.obj",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/cube.obj"),
    ),
    (
        "small.obj",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/small.obj"),
    ),
    (
        "tiny.3mf",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/tiny.3mf"),
    ),
    (
        "plain.3mf",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/plain.3mf"),
    ),
    (
        "tiny.amf",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/tiny.amf"),
    ),
    (
        "shifted.amf",
        include_bytes!("../../../../tests/parity/export-stl-direct/shifted.amf"),
    ),
    (
        "multi.amf",
        include_bytes!("../../../../tests/parity/export-stl-direct/multi.amf"),
    ),
    (
        "tiny.drc",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/tiny.drc"),
    ),
    (
        "saved.3mf",
        include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf"),
    ),
    (
        "inch.stl",
        include_bytes!("../../../../tests/parity/convert-unit-inputs/inch.stl"),
    ),
    (
        "rotated-two-cubes.3mf",
        include_bytes!(
            "../../../../tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf"
        ),
    ),
];

#[path = "cli_convert_unit_inputs/single_3mf_transforms.rs"]
mod single_3mf_transforms;

#[path = "cli_convert_unit_inputs/settings_only.rs"]
mod settings_only;

#[test]
fn obj_inch_convert_unit_slices_like_native() {
    compare("obj-inch", &["inch.obj"]);
}

#[test]
fn obj_meter_convert_unit_slices_like_native() {
    compare("obj-meter", &["meter.obj"]);
}

#[test]
fn multi_obj_convert_unit_slices_like_native() {
    compare("multi-obj", &["inch.obj", "cube.obj"]);
}

#[test]
fn plain_3mf_convert_unit_slices_like_native() {
    compare("plain-3mf", &["tiny.3mf"]);
}

#[test]
fn amf_convert_unit_slices_like_native() {
    compare("amf", &["tiny.amf"]);
}

#[test]
fn obj_amf_convert_unit_slices_like_native() {
    compare("obj-amf", &["inch.obj", "tiny.amf"]);
}

#[test]
fn obj_plain_3mf_convert_unit_slices_like_native() {
    compare("obj-plain-3mf", &["inch.obj", "tiny.3mf"]);
}

#[test]
fn plain_3mf_validation_refusal_matches_native() {
    compare("plain-refused", &["plain.3mf"]);
}

#[test]
fn obj_control_matrix_matches_native() {
    control_matrix("inch.obj");
}

#[test]
fn plain_3mf_control_matrix_matches_native() {
    control_matrix("tiny.3mf");
}

#[test]
fn amf_control_matrix_matches_native() {
    control_matrix("tiny.amf");
}

#[test]
fn drc_control_matrix_matches_native() {
    control_matrix("tiny.drc");
}

#[test]
fn amf_shifted_and_multi_controls_match_native() {
    for (label, input) in [("shifted", "shifted.amf"), ("multi", "multi.amf")] {
        for convert in [false, true] {
            let mut flags = vec!["--slice", "1", "--arrange", "1", "--outputdir", "out"];
            if convert {
                flags.push("--convert-unit");
            }
            compare_case(
                &format!("amf-{label}-control-{convert}"),
                &[input],
                &flags,
                true,
            );
        }
    }
}

#[test]
fn info_tiny_3mf_convert_unit_matches_native() {
    compare_case(
        "info-3mf-convert",
        &["tiny.3mf"],
        &["--info", "--convert-unit"],
        false,
    );
}

#[test]
fn convert_unit_and_rotate_orders_match_native() {
    for (input, presets) in [("tiny.3mf", true), ("saved.3mf", false)] {
        for flags in [
            &[
                "--slice",
                "1",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "--convert-unit",
                "--rotate",
                "30",
            ][..],
            &[
                "--slice",
                "1",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "--rotate",
                "30",
                "--convert-unit",
            ],
            &[
                "--slice",
                "1",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "--convert-unit",
                "--rotate-x",
                "90",
            ],
            &[
                "--slice",
                "1",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "--rotate-x",
                "90",
                "--convert-unit",
            ],
        ] {
            compare_case(
                &format!("rotate-{input}-{}", flags.join("_")),
                &[input],
                flags,
                presets,
            );
        }
    }
}

#[test]
fn single_3mf_export_transforms_are_refused() {
    for flags in [
        &["--export-3mf", "out/x.3mf", "--scale", "20"][..],
        &["--export-3mf", "out/x.3mf", "--rotate", "30"],
        &["--export-3mf", "out/x.3mf", "--rotate-x", "90"],
        &["--export-stl", "--outputdir", "out", "--scale", "20"],
        &["--export-stl", "--outputdir", "out", "--rotate", "30"],
        &["--export-stl", "--outputdir", "out", "--rotate-x", "90"],
    ] {
        let root = tempfile::Builder::new()
            .prefix("cli-convert-unit-refusal-")
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let cwd = root.join("ares");
        fs::create_dir_all(cwd.join("out")).unwrap();
        for (name, bytes) in FIXTURES {
            fs::write(cwd.join(name), bytes).unwrap();
        }
        let argv: Vec<&str> = ["--debug", "0"]
            .into_iter()
            .chain(flags.iter().copied())
            .chain(["saved.3mf"])
            .collect();
        let code = super::invoke_cli(Path::new(env!("CARGO_BIN_EXE_ares")), &cwd, &argv);
        assert_eq!(code, Some(2), "{flags:?} at {root:?}");
        assert!(!cwd.join("out/x.3mf").exists(), "{flags:?} at {root:?}");
        assert!(
            !cwd.join("out/stl/obj_1_two-region-prism.stl").exists(),
            "{flags:?} at {root:?}"
        );
    }
}

fn control_matrix(input: &str) {
    for convert in [false, true] {
        for slice in ["0", "1"] {
            for arrange in [false, true] {
                let mut flags = vec!["--slice", slice];
                flags.extend(arrange.then_some(["--arrange", "1"]).into_iter().flatten());
                flags.extend(["--outputdir", "out"]);
                flags.extend(convert.then_some("--convert-unit"));
                compare_case(
                    &format!("{input}-c{convert}-s{slice}-a{arrange}"),
                    &[input],
                    &flags,
                    true,
                );
            }
        }
    }
}

fn compare(label: &str, inputs: &[&str]) {
    compare_case(
        label,
        inputs,
        &[
            "--slice",
            "1",
            "--arrange",
            "1",
            "--outputdir",
            "out",
            "--convert-unit",
        ],
        true,
    );
}

fn compare_case(label: &str, inputs: &[&str], flags: &[&str], presets: bool) {
    compare_case_channels(label, inputs, flags, presets, (true, true));
}

fn compare_case_without_stdout(label: &str, inputs: &[&str], flags: &[&str], presets: bool) {
    compare_case_channels(label, inputs, flags, presets, (false, true));
}

fn compare_case_result_only(label: &str, inputs: &[&str], flags: &[&str], presets: bool) {
    compare_case_channels(label, inputs, flags, presets, (true, false));
}

fn compare_case_channels(
    label: &str,
    inputs: &[&str],
    flags: &[&str],
    presets: bool,
    (check_stdout, check_gcode): (bool, bool),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-convert-unit-inputs-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let preset_files_written = if presets {
        Some(preset_files(
            &root,
            "Creality",
            "Creality Ender-3 0.4 nozzle",
        ))
    } else {
        None
    };
    let mut argv = vec!["--debug".to_owned(), "0".to_owned()];
    argv.extend(flags.iter().map(|flag| (*flag).to_owned()));
    if let Some(presets) = &preset_files_written {
        argv.extend([
            "--load-settings".to_owned(),
            presets[..2].join(";"),
            "--load-filaments".to_owned(),
            presets[2..].join(";"),
        ]);
    }
    argv.extend(inputs.iter().map(|input| (*input).to_owned()));
    let argv_ref: Vec<&str> = argv.iter().map(String::as_str).collect();
    let run = |bin: &Path, engine: &str| -> PathBuf {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        for (name, bytes) in FIXTURES {
            fs::write(cwd.join(name), bytes).unwrap();
        }
        let _ = super::invoke_cli(bin, &cwd, &argv_ref);
        cwd
    };
    let native_cwd = run(runner.bin(), "native");
    let ares_cwd = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    assert_eq!(
        fs::read(root.join("ares/exit")).unwrap(),
        fs::read(root.join("native/exit")).unwrap(),
        "exit code: {context}"
    );
    for channel in ["stdout.log", "stderr.log"] {
        if channel == "stdout.log" && !check_stdout {
            continue;
        }
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    assert_eq!(
        super::cli_inventory(&ares_cwd),
        super::cli_inventory(&native_cwd),
        "inventory: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    if check_gcode {
        let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).ok();
        let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).ok();
        match (native_gcode, ares_gcode) {
            (Some(native), Some(ares)) => {
                compare_ordered_bytes_generator_only(&native, &ares)
                    .unwrap_or_else(|error| panic!("gcode: {context}: {error}"));
            }
            (None, None) => {}
            _ => panic!("gcode presence mismatch: {context}"),
        }
    }
}
