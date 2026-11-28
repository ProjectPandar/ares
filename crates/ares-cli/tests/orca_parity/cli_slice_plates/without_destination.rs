use std::{
    fs,
    io::{Cursor, Read, Write},
    os::unix::fs::symlink,
};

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
fn selected_plate_without_destination_keeps_only_the_report() {
    compare(false, 0);
}

#[test]
fn selected_plate_with_explicit_destination_keeps_gcode_and_report() {
    compare(true, 0);
}

#[test]
fn selected_plate_without_destination_reports_a_template_export_failure() {
    compare(false, 156);
}

fn compare(explicit: bool, exit: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-slice-destination-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let input = fs::read(source.join("saved.3mf")).unwrap();
    let input = if exit == 0 {
        input
    } else {
        invalid_template(&input)
    };
    let report_path = if explicit {
        "out/result.json"
    } else {
        "result.json"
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
    let [native, ares] =
        [("native", runner.bin().as_path()), ("ares", &installed)].map(|(engine, binary)| {
            let run = root.join(engine);
            let cwd = run.join("cwd");
            fs::create_dir_all(cwd.join("inputs")).unwrap();
            fs::write(cwd.join("inputs/input.3mf"), &input).unwrap();
            let mut argv = vec!["--slice", "1"];
            if exit != 0 {
                // Suppress the diagnostic file as in cli_debug_zero_creates_no_default_log.
                argv.extend(["--debug", "0"]);
            }
            if explicit {
                fs::create_dir(cwd.join("out")).unwrap();
                argv.extend(["--outputdir", "out"]);
            }
            argv.push("inputs/input.3mf");
            assert_eq!(
                invoke(binary, &cwd, &argv),
                Some(exit),
                "{run:?}: {}",
                fs::read_to_string(run.join("stderr.log")).unwrap(),
            );
            let expected = if explicit {
                vec![
                    "inputs/",
                    "inputs/input.3mf",
                    "out/",
                    "out/plate_1.gcode",
                    report_path,
                ]
            } else {
                vec!["inputs/", "inputs/input.3mf", report_path]
            };
            assert_eq!(inventory(&cwd), expected, "public artifacts: {run:?}");
            assert!(
                inventory(&run.join("tmp"))
                    .iter()
                    .all(|path| path.ends_with('/')),
                "temporary files left behind: {run:?}"
            );
            assert_eq!(fs::read(cwd.join("inputs/input.3mf")).unwrap(), input);
            let report = fs::read(cwd.join(report_path)).unwrap();
            let payload: Value = serde_json::from_slice(&report).unwrap();
            assert_eq!(payload["plate_index"], 1, "{run:?}");
            if exit == 0 {
                assert_eq!(payload["return_code"], 0, "{run:?}");
                let [plate] = payload["sliced_plates"].as_array().unwrap().as_slice() else {
                    panic!("one completed plate: {run:?}");
                };
                assert_eq!(plate["id"], 1, "{run:?}");
                assert_eq!(plate["triangle_count"], 12, "{run:?}");
                assert!(
                    fs::read(run.join("stdout.log")).unwrap().is_empty(),
                    "{run:?}"
                );
                assert!(
                    fs::read(run.join("stderr.log")).unwrap().is_empty(),
                    "{run:?}"
                );
            } else {
                assert_eq!(payload["return_code"], -100, "{run:?}");
                let stderr = fs::read_to_string(run.join("stderr.log")).unwrap();
                assert!(
                    stderr.contains("layer_change_gcode Parsing error"),
                    "{run:?}: {stderr}"
                );
            }
            report
        });
    assert_eq!(
        String::from_utf8(result_comparison_bytes(&ares)).unwrap(),
        String::from_utf8(result_comparison_bytes(&native)).unwrap(),
        "whole result report: {root:?}",
    );
    if explicit {
        let native = fs::read(root.join("native/cwd/out/plate_1.gcode")).unwrap();
        let ares = fs::read(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
        compare_ordered_bytes_generator_only(&native, &ares)
            .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    }
}

fn invalid_template(input: &[u8]) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["layer_change_gcode"] = "; probe={unknown_export_probe}".into();
            output
                .start_file(member.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(member).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}
