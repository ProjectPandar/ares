use std::{fs, path::PathBuf};

use serde_json::Value;

use crate::{case_support::fifo_case, runner::OrcaRunner};

const PRESETS: [&str; 4] = [
    "--load-settings",
    "tests/parity/cli-explicit-machine-limits/machine.json;tests/parity/cli-explicit-machine-limits/process.json",
    "--load-filaments",
    "tests/parity/cli-explicit-machine-limits/filament.json",
];

struct Action {
    name: &'static str,
    args: &'static [&'static str],
}

const ACTIONS: [Action; 6] = [
    Action {
        name: "info",
        args: &["--info"],
    },
    Action {
        name: "export_stl",
        args: &["--export-stl"],
    },
    Action {
        name: "export_settings",
        args: &["--export-settings", "out/s.json"],
    },
    Action {
        name: "export_3mf",
        args: &["--export-3mf", "x.3mf"],
    },
    Action {
        name: "slice",
        args: &["--slice", "1"],
    },
    Action {
        name: "help",
        args: &["--help"],
    },
];

fn messages(records: &[Value]) -> Vec<String> {
    records
        .iter()
        .filter_map(|record| record["message"].as_str().map(str::to_owned))
        .collect()
}

struct Case<'a> {
    label: &'a str,
    fixture: &'a str,
    project: &'a std::path::Path,
    args: &'a [&'a str],
    exit: i32,
    loading_finished: bool,
}

fn compare_pipe(runner: &OrcaRunner, ares: &std::path::Path, case: Case<'_>) {
    let Case {
        label,
        fixture,
        project,
        args,
        exit,
        loading_finished,
    } = case;
    let root = tempfile::Builder::new()
        .prefix("pipe-actions-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = fifo_case::run(
        runner.bin(),
        &root.join("native"),
        project,
        args,
        (true, exit),
    );
    let ares_records = fifo_case::run(ares, &root.join("ares"), project, args, (true, exit));
    let native_messages = messages(&native);
    let ares_messages = messages(&ares_records);
    let mut ares_iter = ares_messages.iter();
    for message in &native_messages {
        assert!(
            ares_iter.any(|candidate| candidate == message),
            "{label} {fixture}: Native message {message:?} missing/out of order; native={native_messages:?} ares={ares_messages:?} at {root:?}"
        );
    }
    let starts = ares_messages
        .iter()
        .filter(|message| *message == "Start to load files")
        .count();
    assert_eq!(starts, 1, "{label} {fixture}: Start count at {root:?}");
    let loading = ares_messages
        .iter()
        .any(|message| message == "Loading files finished");
    assert_eq!(
        loading, loading_finished,
        "{label} {fixture}: Loading finished presence; ares={ares_messages:?} at {root:?}"
    );
    let done = ares_messages
        .iter()
        .filter(|message| *message == "All done, Success")
        .count();
    assert!(done <= 1, "{label} {fixture}: All done count at {root:?}");
    if native_messages
        .iter()
        .any(|message| message == "All done, Success")
    {
        assert_eq!(done, 1, "{label} {fixture}: All done missing at {root:?}");
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn pipe_single_open_and_message_order_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let ares = std::path::Path::new(env!("CARGO_BIN_EXE_ares"));
    let repo = crate::runner::repo_root();
    let fixtures = [
        ("stl-raw", "tests/parity/cube10.stl", Vec::<String>::new()),
        (
            "stl-presets",
            "tests/parity/cube10.stl",
            PRESETS
                .iter()
                .map(|value| {
                    if value.starts_with("tests/") {
                        if value.contains(';') {
                            value
                                .split(';')
                                .map(|part| repo.join(part).display().to_string())
                                .collect::<Vec<_>>()
                                .join(";")
                        } else {
                            repo.join(value).display().to_string()
                        }
                    } else {
                        (*value).to_owned()
                    }
                })
                .collect(),
        ),
        (
            "saved-3mf",
            "tests/parity/interface-shells/two-region-prism.3mf",
            Vec::new(),
        ),
    ];
    let mut cases: Vec<(String, Vec<&'static str>)> = ACTIONS
        .iter()
        .map(|action| (action.name.to_owned(), action.args.to_vec()))
        .collect();
    for first in &ACTIONS {
        for second in &ACTIONS {
            if first.name != second.name {
                let mut args = first.args.to_vec();
                args.extend(second.args.iter().copied());
                cases.push((format!("{}+{}", first.name, second.name), args));
            }
        }
    }
    for (fixture, source, preset_args) in fixtures {
        let project: PathBuf = repo.join(source);
        for (label, action_args) in &cases {
            let mut owned: Vec<String> = vec![
                "--debug".into(),
                "0".into(),
                "--outputdir".into(),
                "out".into(),
            ];
            owned.extend(preset_args.iter().cloned());
            owned.extend(action_args.iter().map(|arg| (*arg).to_owned()));
            let args: Vec<&str> = owned.iter().map(String::as_str).collect();
            let exit = if fixture == "stl-raw" && action_args.contains(&"--slice") {
                205
            } else {
                0
            };
            compare_pipe(
                &runner,
                ares,
                Case {
                    label,
                    fixture,
                    project: &project,
                    args: &args,
                    exit,
                    loading_finished: true,
                },
            );
        }
    }
}

#[test]
fn pipe_failure_stages_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let ares = std::path::Path::new(env!("CARGO_BIN_EXE_ares"));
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
    let cube = repo.join("tests/parity/cube10.stl");
    let saved = repo.join("tests/parity/interface-shells/two-region-prism.3mf");
    let missing_stl = repo.join("tests/parity/missing-input.stl");
    let missing_3mf = repo.join("tests/parity/missing-input.3mf");
    let bad_preset = cube.display().to_string();
    let actions = ACTIONS
        .iter()
        .filter(|action| {
            matches!(
                action.name,
                "slice" | "info" | "export_settings" | "export_3mf"
            )
        })
        .collect::<Vec<_>>();
    for action in actions {
        let run = |kind: &str,
                   project: &std::path::Path,
                   extra: &[&str],
                   include_presets: bool,
                   exit: i32,
                   loading_finished: bool| {
            let label = format!("{kind}+{}", action.name);
            let mut owned: Vec<String> = vec![
                "--debug".into(),
                "0".into(),
                "--outputdir".into(),
                "out".into(),
            ];
            if include_presets {
                owned.extend(presets.iter().cloned());
            }
            owned.extend(action.args.iter().map(|arg| (*arg).to_owned()));
            owned.extend(extra.iter().map(|arg| (*arg).to_owned()));
            let args: Vec<&str> = owned.iter().map(String::as_str).collect();
            compare_pipe(
                &runner,
                ares,
                Case {
                    label: &label,
                    fixture: kind,
                    project,
                    args: &args,
                    exit,
                    loading_finished,
                },
            );
        };
        run("missing_stl", &missing_stl, &[], true, 253, false);
        run("missing_3mf", &missing_3mf, &[], false, 253, false);
        run(
            "unreadable_preset",
            &cube,
            &[
                "--load-settings",
                &bad_preset,
                "--load-filaments",
                &bad_preset,
            ],
            false,
            251,
            false,
        );
        run("plate9", &saved, &["--slice", "9"], false, 254, true);
        run(
            "slicedata_conflict",
            &cube,
            &[
                "--load-slicedata",
                "out/sd",
                "--export-slicedata",
                "out/sd2",
            ],
            true,
            254,
            true,
        );
        run(
            "clone_refusal",
            &cube,
            &["--clone-objects", "1"],
            false,
            254,
            false,
        );
        run(
            "ids_refusal",
            &cube,
            &["--load-filament-ids", "1"],
            false,
            254,
            false,
        );
    }
}
