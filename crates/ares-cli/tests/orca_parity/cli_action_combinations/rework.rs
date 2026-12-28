#![cfg(target_os = "linux")]

use std::fs;

use super::compare::{Case, compare_case};

const PRESETS: [&str; 4] = [
    "--load-settings",
    "tests/parity/cli-explicit-machine-limits/machine.json;tests/parity/cli-explicit-machine-limits/process.json",
    "--load-filaments",
    "tests/parity/cli-explicit-machine-limits/filament.json",
];

pub(super) fn run_cases(cases: &[Case<'_>]) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = crate::runner::repo_root();
    let presets = PRESETS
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
        .collect::<Vec<_>>();
    let mut failures = Vec::new();
    for (label, actions, inputs) in cases {
        let root = tempfile::Builder::new()
            .prefix("cli-action-rework-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input_dir = root.join("input");
        fs::create_dir_all(&input_dir).unwrap();
        let mut paths = Vec::new();
        for (name, source) in inputs {
            let path = input_dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::copy(repo.join(source), &path).unwrap();
            paths.push(path.display().to_string());
        }
        let mut args: Vec<String> = ["--debug", "0", "--outputdir", "out"]
            .into_iter()
            .map(String::from)
            .collect();
        if !label.starts_with("no-presets") {
            args.extend(presets.iter().cloned());
        }
        args.extend(actions.iter().cloned());
        args.extend(paths);
        if let Err(error) = compare_case(&runner, &root, &args) {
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

#[test]
fn action_combination_rework_matches_native() {
    let a = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let stl = [
        ("cube10.stl".to_owned(), "tests/parity/cube10.stl"),
        (
            "b.stl".to_owned(),
            "tests/parity/cli-explicit-machine-limits/cube10.stl",
        ),
        ("overhang.stl".to_owned(), "tests/parity/overhang.stl"),
    ];
    let two = vec![stl[0].clone(), stl[1].clone()];
    let sizes = vec![stl[0].clone(), stl[2].clone()];
    let cases = vec![
        (
            "ids-range".to_owned(),
            a(&["--load-filament-ids", "2", "--uptodate"]),
            vec![stl[0].clone()],
        ),
        (
            "tower-two-settings".to_owned(),
            a(&[
                "--load-filament-ids",
                "1,1",
                "--export-settings",
                "out/s.json",
            ]),
            two.clone(),
        ),
        (
            "tower-slice-settings".to_owned(),
            a(&[
                "--slice",
                "1",
                "--orient",
                "2",
                "--arrange",
                "1",
                "--export-settings",
                "out/s.json",
                "--load-filament-ids",
                "1",
            ]),
            vec![stl[0].clone()],
        ),
        ("info-forward".to_owned(), a(&["--info"]), sizes.clone()),
        (
            "info-reverse".to_owned(),
            a(&["--info"]),
            vec![sizes[1].clone(), sizes[0].clone()],
        ),
        (
            "info-clone".to_owned(),
            a(&["--info", "--clone-objects", "2,1"]),
            sizes.clone(),
        ),
        (
            "stls-clone".to_owned(),
            a(&["--export-stls", "out/stls", "--clone-objects", "2,1"]),
            sizes.clone(),
        ),
        (
            "export-3mf-forward".to_owned(),
            a(&["--export-3mf", "x.3mf"]),
            sizes.clone(),
        ),
        (
            "export-3mf-reverse".to_owned(),
            a(&["--export-3mf", "x.3mf"]),
            vec![sizes[1].clone(), sizes[0].clone()],
        ),
        (
            "no-presets-metadata".to_owned(),
            a(&["--arrange", "1", "--metadata-name", "a"]),
            vec![stl[0].clone()],
        ),
        (
            "export-3mf-slice".to_owned(),
            a(&["--slice", "1", "--export-3mf", "x.3mf"]),
            sizes.clone(),
        ),
    ];
    run_cases(&cases);
}
