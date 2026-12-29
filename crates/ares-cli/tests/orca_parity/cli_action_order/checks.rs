use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    case_support::cli_cases::cli_slicedata_load::case_root,
    runner::{OrcaRunner, repo_root},
};

use super::support::{ares_bin, compare_files, run_side};

const BBL: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const NON_BBL: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const STL: &str = "tests/parity/stl-exact-repeated-corners/clean.stl";

#[derive(Clone, Copy)]
enum Fixture {
    Bbl,
    NonBbl,
    Stl,
}

impl Fixture {
    fn file(self) -> PathBuf {
        repo_root().join(match self {
            Self::Bbl => BBL,
            Self::NonBbl => NON_BBL,
            Self::Stl => STL,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bbl => "x1c-stock.3mf",
            Self::NonBbl => "mk4-stock.3mf",
            Self::Stl => "clean.stl",
        }
    }
}

fn compat(name: &str) -> String {
    repo_root()
        .join("tests/parity/validation/cli-exit/compat17")
        .join(name)
        .display()
        .to_string()
}

fn command(input: Fixture, words: &[&str], with_presets: bool) -> Vec<String> {
    let mut argv = vec!["--debug".to_owned(), "0".to_owned()];
    if matches!(input, Fixture::Stl) && with_presets {
        argv.extend([
            "--load-settings".to_owned(),
            format!(
                "{};{}",
                compat("machine-same-name.json"),
                compat("process-compatible-including.json")
            ),
            "--load-filaments".to_owned(),
            compat("filament-generic-pla.json"),
        ]);
    }
    argv.extend(["--outputdir".to_owned(), "out".to_owned()]);
    argv.extend(words.iter().map(|arg| (*arg).to_owned()));
    argv.push(input.name().to_owned());
    argv
}

fn compare(
    runner: &OrcaRunner,
    name: &str,
    input: Fixture,
    words: &[&str],
    with_presets: bool,
) -> Result<(), String> {
    let root = case_root(name);
    let fixture = fs::read(input.file()).unwrap();
    let argv = command(input, words, with_presets);
    let argv_ref: Vec<&str> = argv.iter().map(String::as_str).collect();
    let prepare = |cwd: &Path| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join(input.name()), &fixture).unwrap();
    };
    let native = run_side(runner.bin(), &root.join("native"), &argv_ref, &prepare);
    let ares = run_side(ares_bin(), &root.join("ares"), &argv_ref, &prepare);
    let files = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        compare_files(&native.files, &ares.files, &root);
    }));
    let files_error = files.err().map(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .unwrap_or_else(|| "file comparison panicked".to_owned())
    });
    if native.code == ares.code
        && native.stdout == ares.stdout
        && native.stderr == ares.stderr
        && files_error.is_none()
    {
        return Ok(());
    }
    Err(format!(
        "{name}: native {:?} ares {:?}; stdout native {:?} ares {:?}; stderr native {:?} ares {:?}; files {:?} at {root:?}",
        native.code,
        ares.code,
        String::from_utf8_lossy(&native.stdout),
        String::from_utf8_lossy(&ares.stdout),
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr),
        files_error,
    ))
}

fn compare_condition(
    runner: &OrcaRunner,
    label: &str,
    condition_index: usize,
    condition: &[&str],
    with_presets: bool,
) -> Vec<String> {
    let actions: &[(&str, &[&str])] = &[
        ("settings", &["--export-settings", "settings.json"]),
        ("info", &["--info"]),
        ("stl", &["--export-stl"]),
    ];
    let inputs = [
        ("bbl", Fixture::Bbl),
        ("nonbbl", Fixture::NonBbl),
        ("stl", Fixture::Stl),
    ];
    let mut failures = Vec::new();
    for (action_name, action) in actions {
        for (input_name, input) in inputs {
            let name = format!("preloop-{label}-{condition_index}-{action_name}-{input_name}");
            let mut words = action.to_vec();
            words.extend_from_slice(condition);
            if let Some(failure) = compare(runner, &name, input, &words, with_presets).err() {
                failures.push(failure);
            }
        }
    }
    failures
}

fn run_matrix(runner: &OrcaRunner, label: &str, conditions: &[Vec<&str>], with_presets: bool) {
    let mut failures = Vec::new();
    for (condition_index, condition) in conditions.iter().enumerate() {
        failures.extend(compare_condition(
            runner,
            label,
            condition_index,
            condition,
            with_presets,
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn wrong_plate_check_precedes_front_actions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let conditions = [vec!["--slice", "5"], vec!["--slice", "-1"]];
    run_matrix(&runner, "wrong-plate", &conditions, true);
}

#[test]
fn arrange_failure_precedes_front_actions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let conditions = [vec!["--slice", "1", "--scale", "40", "--arrange", "1"]];
    run_matrix(&runner, "arrange-failure", &conditions, true);
}

#[test]
fn missing_custom_gcodes_precede_front_actions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let conditions = [vec!["--slice", "1", "--load-custom-gcodes", "missing.json"]];
    run_matrix(&runner, "missing-custom-gcodes", &conditions, false);
}

#[test]
fn missing_downward_file_precedes_front_actions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let conditions = [vec![
        "--slice",
        "1",
        "--downward-check",
        "--downward-settings",
        "missing.json",
    ]];
    run_matrix(&runner, "missing-downward", &conditions, true);
}

#[test]
fn scale_zero_precedes_front_actions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let conditions = [vec!["--slice", "1", "--scale", "0"]];
    run_matrix(&runner, "scale-zero", &conditions, true);
}

#[test]
fn help_waits_for_failed_strict_project_load() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = crate::case_support::cli_cases::cli_slicedata_load::case_root(
        "preloop-help-strict-load-failure",
    );
    let fixture = fs::read(repo_root().join("tests/parity/validation/cli-exit/range.3mf")).unwrap();
    let prepare = |cwd: &Path| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &fixture).unwrap();
    };
    let argv = [
        "--debug",
        "0",
        "--help",
        "--strict",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    let native = run_side(runner.bin(), &root.join("native"), &argv, &prepare);
    let ares = run_side(ares_bin(), &root.join("ares"), &argv, &prepare);
    // v2.5.5 OrcaSlicer.cpp:6355-6356 prints help in the action loop; the
    // strict load of range.3mf succeeds, so both programs exit 0.
    assert_eq!(native.code, Some(0), "{root:?}");
    assert_eq!(ares.code, native.code, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert!(
        native.stdout.windows(5).any(|word| word == b"Usage"),
        "{root:?}"
    );
    assert!(
        ares.stdout.windows(5).any(|word| word == b"Usage"),
        "{root:?}"
    );
    compare_files(&native.files, &ares.files, &root);
}
