use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{Case, PRESETS, run_cases};

#[test]
fn saved_assemble_arrange_and_info_order_match_native() {
    let cube = ("cube10.stl", "tests/parity/cube10.stl");
    let cases = [
        Case {
            name: "saved-assemble-arrange1-slice0",
            args: &["--slice", "0", "--assemble", "--arrange", "1"],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-scale-arrange1-slice0",
            args: &[
                "--assemble",
                "--scale",
                "0.5",
                "--slice",
                "0",
                "--arrange",
                "1",
            ],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-arrange0-slice0",
            args: &["--slice", "0", "--assemble", "--arrange", "0"],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-noarrange-slice0",
            args: &["--slice", "0", "--assemble"],
            inputs: &[(
                "inch.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-assemble-info",
            args: &["--info", "--assemble"],
            inputs: &[(
                "two.3mf",
                "tests/parity/interface-shells/two-region-prism.3mf",
            )],
            presets: false,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "stl-assemble-info",
            args: &["--info", "--assemble"],
            inputs: &[cube],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-stl-info-input-order",
            args: &["--info"],
            inputs: &[
                (
                    "conv.3mf",
                    "tests/parity/interface-shells/two-region-prism.3mf",
                ),
                ("big.stl", "tests/parity/overhang.stl"),
            ],
            presets: false,
            ignore_orientation_stdout: false,
        },
    ];
    run_cases(&cases);
}

#[test]
fn bbl_saved_single_plate_and_global_arrange_with_presets_match_native() {
    let cases = [
        Case {
            name: "two-plates-slice1-arrange1",
            args: &["--slice", "1", "--arrange", "1"],
            inputs: &[(
                "two-plates.3mf",
                "tests/parity/custom-gcode-overview/two-plates.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "two-plates-slice2-arrange1",
            args: &["--slice", "2", "--arrange", "1"],
            inputs: &[(
                "two-plates.3mf",
                "tests/parity/custom-gcode-overview/two-plates.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
        Case {
            name: "saved-slice0-arrange1",
            args: &["--slice", "0", "--arrange", "1"],
            inputs: &[(
                "saved.3mf",
                "tests/parity/export-stl-saved-project/saved.3mf",
            )],
            presets: true,
            ignore_orientation_stdout: false,
        },
    ];
    run_cases(&cases);
}

#[test]
fn bbl_plain_3mf_slice_0_and_1_arrange_match_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = crate::runner::repo_root();
    let presets: Vec<String> = PRESETS
        .iter()
        .map(|value| {
            if value.starts_with("tests/") {
                value
                    .split(';')
                    .map(|part| repo.join(part).display().to_string())
                    .collect::<Vec<_>>()
                    .join(";")
            } else {
                (*value).to_owned()
            }
        })
        .collect();
    let source = fs::read(repo.join("tests/parity/export-stl-saved-project/saved.3mf")).unwrap();
    let plain_bbl = strip_plate_metadata(&source);
    let mut failures = Vec::new();
    for (label, extra) in [
        ("s0-auto", &["--slice", "0"][..]),
        ("s0-a0", &["--slice", "0", "--arrange", "0"][..]),
        ("s0-a1", &["--slice", "0", "--arrange", "1"][..]),
        ("s1-auto", &["--slice", "1"][..]),
        ("s1-a0", &["--slice", "1", "--arrange", "0"][..]),
        ("s1-a1", &["--slice", "1", "--arrange", "1"][..]),
        ("s1-rep2", &["--slice", "1", "--repetitions", "2"][..]),
        ("s2-auto", &["--slice", "2"][..]),
        ("s2-a1", &["--slice", "2", "--arrange", "1"][..]),
        (
            "s0-a1-oversize",
            &["--scale", "20", "--slice", "0", "--arrange", "1"][..],
        ),
        (
            "s1-a1-oversize",
            &["--scale", "20", "--slice", "1", "--arrange", "1"][..],
        ),
    ] {
        let root = tempfile::Builder::new()
            .prefix(&format!("cli-bbl-plain-{label}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("bbl-plain.3mf");
        fs::write(&input, &plain_bbl).unwrap();
        let mut args: Vec<String> = ["--debug", "0", "--outputdir", "out"]
            .into_iter()
            .map(String::from)
            .collect();
        args.extend(presets.iter().cloned());
        args.extend(extra.iter().map(|arg| (*arg).to_owned()));
        args.push(input.display().to_string());
        if let Err(error) =
            super::super::action_combinations::compare::compare_case(&runner, &root, &args)
        {
            failures.push(format!("{label}: {error}"));
        }
        let _ = fs::remove_dir_all(&root);
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn strip_plate_metadata(source: &[u8]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if matches!(
            name.as_str(),
            "Metadata/model_settings.config"
                | "Metadata/slice_info.config"
                | "Metadata/project_settings.config"
        ) {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let options =
            zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
