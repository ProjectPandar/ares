//! Preset-file loading, `--uptodate` refresh, and machine/process compatibility
//! precede the mixed-filament slot gate across CLI actions
//! (`OrcaSlicer.cpp:2204-3005,4228-4242`).

use super::{Case, Fixture, OrcaRunner, repo_root, run_table};

fn compat17(file: &str) -> String {
    repo_root()
        .join("tests/parity/validation/cli-exit/compat17")
        .join(file)
        .display()
        .to_string()
}

fn push_cases(
    out: &mut Vec<Case>,
    fixture: Fixture,
    actions: &[(&'static str, &[&str])],
    presets: &[(&'static str, Vec<String>)],
    inputs: &[&str],
) {
    for &(action_name, action) in actions {
        for (preset_name, preset) in presets {
            let mut args: Vec<String> = action.iter().map(|&arg| arg.to_owned()).collect();
            args.extend(["--outputdir".to_owned(), "out".to_owned()]);
            args.extend(preset.iter().cloned());
            args.extend(inputs.iter().map(|&input| input.to_owned()));
            let label = Box::leak(format!("{action_name}_{preset_name}").into_boxed_str());
            out.push(Case {
                label,
                fixture,
                args,
            });
        }
    }
}

#[test]
fn preset_file_errors_precede_the_orphan_mixed_slot() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let incomp = format!(
        "{};{}",
        compat17("machine-same-name.json"),
        compat17("process-compatible-excluding.json")
    );
    let excl = compat17("process-compatible-excluding.json");
    let presets = [
        (
            "miss",
            vec!["--load-settings".to_owned(), "missing.json".to_owned()],
        ),
        (
            "bad",
            vec!["--load-settings".to_owned(), "bad.json".to_owned()],
        ),
        (
            "type",
            vec!["--load-settings".to_owned(), "type.json".to_owned()],
        ),
        (
            "fmiss",
            vec!["--load-filaments".to_owned(), "missing.json".to_owned()],
        ),
        (
            "fbad",
            vec!["--load-filaments".to_owned(), "bad.json".to_owned()],
        ),
        ("incomp", vec!["--load-settings".to_owned(), incomp]),
        ("excl", vec!["--load-settings".to_owned(), excl]),
        (
            "upmiss",
            vec![
                "--uptodate".to_owned(),
                "--uptodate-settings".to_owned(),
                "missing.json".to_owned(),
            ],
        ),
        ("up", vec!["--uptodate".to_owned()]),
    ];
    let solo_actions: &[(&str, &[&str])] = &[
        ("info", &["--info"]),
        ("mesh", &["--inspect-mesh"]),
        ("paint", &["--inspect-paint"]),
        ("strict", &["--strict"]),
        ("s0", &["--slice", "0"]),
        ("s0rep", &["--slice", "0", "--repetitions", "2"]),
        ("s1", &["--slice", "1"]),
        ("s9", &["--slice", "9"]),
        ("stl", &["--export-stl"]),
        ("es", &["--export-settings", "out/set.json"]),
        ("e3", &["--export-3mf", "out/e.3mf"]),
    ];
    let multi_actions: &[(&str, &[&str])] = &[
        ("info_stl", &["--info"]),
        ("s0_stl", &["--slice", "0"]),
        ("es_stl", &["--export-settings", "out/set.json"]),
        ("e3_stl", &["--export-3mf", "out/e.3mf"]),
    ];
    let mut cases = Vec::new();
    push_cases(
        &mut cases,
        Fixture::Orphan,
        solo_actions,
        &presets,
        &["@3mf"],
    );
    push_cases(
        &mut cases,
        Fixture::Orphan,
        multi_actions,
        &presets,
        &["@3mf", "@stl"],
    );
    let failures = run_table(&runner, &cases);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `--uptodate` replaces the refused value before the value check (`:4275-4283`), so only the
/// later refusals of the plate number and of copies remain (`:4938-4949,5291-5297`).
#[test]
fn uptodate_refresh_precedes_the_value_check() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut cases = Vec::new();
    push_cases(
        &mut cases,
        Fixture::InvalidValue,
        &[
            ("v0", &["--slice", "0"]),
            ("v0rep", &["--slice", "0", "--repetitions", "2"]),
            ("v9", &["--slice", "9"]),
            ("v9rep", &["--slice", "9", "--repetitions", "2"]),
        ],
        &[("saved", Vec::new()), ("up", vec!["--uptodate".to_owned()])],
        &["@3mf"],
    );
    let failures = run_table(&runner, &cases);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn warning_routes_match_native_for_presets_uptodate_and_machine_compatibility() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let incomp = format!(
        "{};{}",
        compat17("machine-same-name.json"),
        compat17("process-compatible-excluding.json")
    );
    let p1s = repo_root()
        .join("OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab P1S 0.4 nozzle.json")
        .display()
        .to_string();
    let upward_ok = format!("{p1s};{}", compat17("process-compatible-excluding.json"));
    let mut cases = Vec::new();
    let solo_presets = [
        (
            "type",
            vec!["--load-settings".to_owned(), "type.json".to_owned()],
        ),
        ("incomp", vec!["--load-settings".to_owned(), incomp.clone()]),
        (
            "upmiss",
            vec![
                "--uptodate".to_owned(),
                "--uptodate-settings".to_owned(),
                "missing.json".to_owned(),
            ],
        ),
        ("up", vec!["--uptodate".to_owned()]),
    ];
    push_cases(
        &mut cases,
        Fixture::Warning,
        &[
            ("info", &["--info"]),
            ("mesh", &["--inspect-mesh"]),
            ("stl", &["--export-stl"]),
        ],
        &solo_presets,
        &["@3mf"],
    );
    push_cases(
        &mut cases,
        Fixture::Warning,
        &[("mesh", &["--inspect-mesh"])],
        &[
            (
                "miss",
                vec!["--load-settings".to_owned(), "missing.json".to_owned()],
            ),
            (
                "bad",
                vec!["--load-settings".to_owned(), "bad.json".to_owned()],
            ),
            (
                "fmiss",
                vec!["--load-filaments".to_owned(), "missing.json".to_owned()],
            ),
            (
                "fbad",
                vec!["--load-filaments".to_owned(), "bad.json".to_owned()],
            ),
        ],
        &["@3mf"],
    );
    push_cases(
        &mut cases,
        Fixture::Warning,
        &[("info", &["--info"])],
        &[("upward_ok", vec!["--load-settings".to_owned(), upward_ok])],
        &["@3mf"],
    );
    push_cases(
        &mut cases,
        Fixture::Warning,
        &[
            ("s0_stl", &["--slice", "0"]),
            ("info_stl", &["--info"]),
            ("es_stl", &["--export-settings", "out/set.json"]),
        ],
        &[
            (
                "miss",
                vec!["--load-settings".to_owned(), "missing.json".to_owned()],
            ),
            (
                "bad",
                vec!["--load-settings".to_owned(), "bad.json".to_owned()],
            ),
            (
                "type",
                vec!["--load-settings".to_owned(), "type.json".to_owned()],
            ),
            (
                "fmiss",
                vec!["--load-filaments".to_owned(), "missing.json".to_owned()],
            ),
            (
                "fbad",
                vec!["--load-filaments".to_owned(), "bad.json".to_owned()],
            ),
            ("incomp", vec!["--load-settings".to_owned(), incomp]),
            (
                "upmiss",
                vec![
                    "--uptodate".to_owned(),
                    "--uptodate-settings".to_owned(),
                    "missing.json".to_owned(),
                ],
            ),
        ],
        &["@3mf", "@stl"],
    );
    let failures = run_table(&runner, &cases);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
