#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::transform_fixtures::{box_3mf, box_obj, box_stl};

pub(super) struct Case {
    pub(super) name: String,
    pub(super) args: Vec<String>,
    pub(super) inputs: Vec<(String, Vec<u8>)>,
    pub(super) presets: bool,
}

fn artifact_root() -> PathBuf {
    tempfile::Builder::new()
        .prefix("cli-transform-units-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn stage_native_project(runner: &crate::runner::OrcaRunner, repo: &Path, name: &str) -> Vec<u8> {
    let root = artifact_root();
    fs::create_dir_all(root.join("out")).unwrap();
    fs::write(root.join("tiny.stl"), box_stl(0.0001)).unwrap();
    let preset = repo.join("tests/parity/cli-explicit-machine-limits");
    let status = Command::new(runner.bin())
        .current_dir(&root)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "--debug",
            "0",
            "--outputdir",
            "out",
            "--export-3mf",
            "saved.3mf",
            "--convert-unit",
            "--load-settings",
            &format!(
                "{};{}",
                preset.join("machine.json").display(),
                preset.join("process.json").display()
            ),
            "--load-filaments",
            &preset.join("filament.json").display().to_string(),
            "tiny.stl",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "Native source export for {name}");
    fs::read(root.join("out/saved.3mf")).unwrap()
}

pub(super) fn compare_cases(cases: &[Case]) {
    compare_cases_with(cases, (false, false));
}
pub(super) fn compare_cases_ignoring_orientation_stdout(cases: &[Case]) {
    compare_cases_with(cases, (true, false));
}

pub(super) fn compare_cases_ignoring_orientation_stdout_native_rerun(cases: &[Case]) {
    compare_cases_with(cases, (true, true));
}

fn compare_cases_with(cases: &[Case], (ignore_orientation_stdout, native_rerun): (bool, bool)) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = crate::runner::repo_root();
    let presets = [
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            repo.join("tests/parity/cli-explicit-machine-limits/machine.json")
                .display(),
            repo.join("tests/parity/cli-explicit-machine-limits/process.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        repo.join("tests/parity/cli-explicit-machine-limits/filament.json")
            .display()
            .to_string(),
    ];
    let mut failures = Vec::new();
    for case in cases {
        let root = artifact_root();
        let input_dir = root.join("input");
        fs::create_dir_all(&input_dir).unwrap();
        let mut paths = Vec::new();
        for (name, bytes) in &case.inputs {
            let path = input_dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, bytes).unwrap();
            paths.push(path.display().to_string());
        }
        let mut args: Vec<String> = ["--debug", "0", "--outputdir", "out"]
            .into_iter()
            .map(String::from)
            .collect();
        if case.presets {
            args.extend(presets.iter().cloned());
        }
        args.extend(case.args.iter().cloned());
        args.extend(paths);
        let result = if ignore_orientation_stdout {
            if native_rerun {
                super::action_combinations::compare::compare_case_ignoring_orientation_stdout_native_rerun(
                    &runner, &root, &args,
                )
            } else {
                super::action_combinations::compare::compare_case_ignoring_orientation_stdout(
                    &runner, &root, &args,
                )
            }
        } else {
            super::action_combinations::compare::compare_case(&runner, &root, &args)
        };
        if let Err(error) = result {
            failures.push(format!("{}: {error}", case.name));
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

#[test]
fn convert_unit_order_and_models_match_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = crate::runner::repo_root();
    let stl15 = box_stl(1.5);
    let obj15 = box_obj(1.5);
    let mf15 = box_3mf(&[(1.5, "box")]);
    let stl10 = box_stl(10.0);
    let inch = box_stl(1.0);
    let meter = box_stl(0.1);
    let big = box_stl(10.0);
    let mf_mixed = box_3mf(&[(0.1, "small"), (1.0, "large")]);
    let saved = stage_native_project(&runner, &repo, "repeat-unit");
    let mut all = Vec::new();
    for (input_name, bytes) in [
        ("box15.stl", stl15.clone()),
        ("box15.obj", obj15),
        ("box15.3mf", mf15),
    ] {
        let actions: &[&str] = if input_name.ends_with(".obj") {
            &[
                "--slice 0",
                "--slice 1",
                "--export-stl",
                "--export-stls out/stls",
            ]
        } else {
            &[
                "--info",
                "--slice 0",
                "--slice 1",
                "--export-stl",
                "--export-stls out/stls",
            ]
        };
        for action in actions {
            for order in ["--scale 10 --convert-unit", "--convert-unit --scale 10"] {
                let mut args: Vec<String> = action
                    .split_whitespace()
                    .chain(order.split_whitespace())
                    .map(str::to_owned)
                    .collect();
                args.shrink_to_fit();
                let label = format!("{input_name}-{action}-{order}");
                all.push(Case {
                    name: label,
                    args,
                    inputs: vec![(input_name.to_owned(), bytes.clone())],
                    presets: true,
                });
            }
        }
    }
    for action in [
        "--info",
        "--slice 0",
        "--slice 1",
        "--export-stl",
        "--export-stls out/stls",
    ] {
        let args = action
            .split_whitespace()
            .chain(["--scale", "0.1", "--convert-unit"])
            .map(str::to_owned)
            .collect();
        all.push(Case {
            name: format!("box10-{action}-scale01"),
            args,
            inputs: vec![("box10.stl".to_owned(), stl10.clone())],
            presets: true,
        });
    }
    for (label, inputs, args) in [
        (
            "inch-metre-info",
            vec![
                ("inch.stl".to_owned(), inch.clone()),
                ("metre.stl".to_owned(), meter),
            ],
            vec!["--info", "--convert-unit"],
        ),
        (
            "big-inch-info",
            vec![
                ("big.stl".to_owned(), big.clone()),
                ("inch.stl".to_owned(), inch),
            ],
            vec!["--info", "--convert-unit"],
        ),
        (
            "mixed-3mf-info",
            vec![("mixed.3mf".to_owned(), mf_mixed.clone())],
            vec!["--info", "--convert-unit"],
        ),
        (
            "mixed-3mf-stls",
            vec![("mixed.3mf".to_owned(), mf_mixed)],
            vec!["--export-stls", "out/stls", "--convert-unit"],
        ),
    ] {
        all.push(Case {
            name: label.to_owned(),
            args: args.into_iter().map(str::to_owned).collect(),
            inputs,
            presets: true,
        });
    }
    all.push(Case {
        name: "repeat-convert-info".to_owned(),
        args: ["--info", "--convert-unit"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        inputs: vec![("saved.3mf".to_owned(), saved.clone())],
        presets: false,
    });
    all.push(Case {
        name: "repeat-convert-slice".to_owned(),
        args: ["--slice", "1", "--convert-unit"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        inputs: vec![("saved.3mf".to_owned(), saved.clone())],
        presets: false,
    });
    for (name, extra) in [
        ("saved-convert-pair-export", &[][..]),
        ("saved-convert-pair-reconvert", &["--convert-unit"][..]),
    ] {
        all.push(Case {
            name: name.to_owned(),
            args: ["--export-stl", "--arrange", "1"]
                .into_iter()
                .chain(extra.iter().copied())
                .map(str::to_owned)
                .collect(),
            inputs: vec![
                ("saved.3mf".to_owned(), saved.clone()),
                ("big.stl".to_owned(), big.clone()),
            ],
            presets: false,
        });
    }
    compare_cases(&all);
}
