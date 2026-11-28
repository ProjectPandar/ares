use std::{fs, io::Cursor, os::unix::fs::symlink};

use serde_json::Value;

use crate::{
    case_support::{
        cli_no_check::inventory,
        export_3mf_sliced::{invoke, write_saved_input},
    },
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn selected_plate_template_failure_writes_the_default_log() {
    compare(true, &[], Some("00000.log"));
}

#[test]
fn selected_plate_template_failure_uses_the_requested_logfile() {
    compare(
        true,
        &["--debug", "1", "--logfile", "logs/slice.log"],
        Some("logs/slice.log"),
    );
}

#[test]
fn selected_plate_template_failure_at_debug_zero_creates_no_log() {
    compare(true, &["--debug", "0"], None);
}

#[test]
fn successful_selected_plate_at_default_verbosity_creates_no_log() {
    compare(false, &[], None);
}

fn compare(invalid: bool, flags: &[&str], logfile: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-template-log-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let input = fs::read(source.join("saved.3mf")).unwrap();
    let input = if invalid {
        with_invalid_template(&input)
    } else {
        input
    };

    let install = root.join("install");
    fs::create_dir_all(install.join("bin")).unwrap();
    symlink(
        repo_root().join("OrcaSlicer/resources"),
        install.join("resources"),
    )
    .unwrap();
    let installed = install.join("bin/ares");
    fs::copy(env!("CARGO_BIN_EXE_ares"), &installed).unwrap();
    let mut argv = vec!["--slice", "1", "--outputdir", "out"];
    argv.extend_from_slice(flags);
    argv.push("inputs/input.3mf");
    let exit = if invalid { 156 } else { 0 };
    let native = root.join("native");
    let ares = root.join("ares");
    for (run, bin) in [(&native, runner.bin().as_path()), (&ares, &installed)] {
        let cwd = run.join("cwd");
        fs::create_dir_all(cwd.join("inputs")).unwrap();
        fs::create_dir(cwd.join("out")).unwrap();
        fs::write(cwd.join("inputs/input.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, &cwd, &argv), Some(exit), "{run:?}");
        assert_eq!(fs::read(cwd.join("inputs/input.3mf")).unwrap(), input);
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["plate_index"], 1, "{root:?}");
    assert_eq!(report["return_code"], if invalid { -100 } else { 0 });
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&native_report),
        "whole result report: {root:?}"
    );

    let mut expected = vec!["inputs/", "inputs/input.3mf", "out/", "out/result.json"];
    if invalid {
        assert!(
            fs::read_to_string(native.join("stderr.log"))
                .unwrap()
                .contains("layer_change_gcode Parsing error"),
            "{root:?}"
        );
    } else {
        expected.push("out/plate_1.gcode");
        compare_ordered_bytes_generator_only(
            &fs::read(native_cwd.join("out/plate_1.gcode")).unwrap(),
            &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    }
    if let Some(path) = logfile {
        if path.starts_with("logs/") {
            expected.push("logs/");
        }
        expected.push(path);
    }
    expected.sort_unstable();
    assert_eq!(
        inventory(&native_cwd),
        expected,
        "Native inventory: {root:?}"
    );
    if let Some(path) = logfile {
        let native_log = fs::read(native_cwd.join(path)).unwrap();
        assert_eq!(
            native_log, b"found slicing or export error for partplate 1\n",
            "Native log bytes: {root:?}"
        );
        assert_eq!(
            fs::read(ares_cwd.join(path)).ok(),
            Some(native_log),
            "log bytes at {path}: {root:?}"
        );
    }
    assert_eq!(inventory(&ares_cwd), expected, "Ares inventory: {root:?}");
}

fn with_invalid_template(input: &[u8]) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut member).unwrap();
            settings["layer_change_gcode"] = "; probe={unknown_export_probe}".into();
            output
                .start_file(member.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut output, &settings).unwrap();
        } else {
            output.raw_copy_file(member).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}
