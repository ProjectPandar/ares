use super::{
    OrcaRunner, OsString, Path, fixture_inputs, fs, inventory, normalized_gcode, normalized_report,
    run,
};

enum Case {
    RefreshSettings,
    RefreshFilaments,
    DisabledDownward,
    MissingFirst,
    MalformedFirst,
}

#[test]
fn repeated_inactive_refresh_settings_match_native() {
    compare(Case::RefreshSettings, true);
}

#[test]
fn joined_inactive_refresh_settings_match_native() {
    compare(Case::RefreshSettings, false);
}

#[test]
fn repeated_inactive_refresh_filaments_match_native() {
    compare(Case::RefreshFilaments, true);
}

#[test]
fn joined_inactive_refresh_filaments_match_native() {
    compare(Case::RefreshFilaments, false);
}

#[test]
fn repeated_disabled_downward_targets_match_native() {
    compare(Case::DisabledDownward, true);
}

#[test]
fn joined_disabled_downward_targets_match_native() {
    compare(Case::DisabledDownward, false);
}

#[test]
fn repeated_downward_targets_report_first_missing_target() {
    compare(Case::MissingFirst, true);
}

#[test]
fn joined_downward_targets_report_first_missing_target() {
    compare(Case::MissingFirst, false);
}

#[test]
fn repeated_downward_targets_report_first_malformed_target() {
    compare(Case::MalformedFirst, true);
}

#[test]
fn joined_downward_targets_report_first_malformed_target() {
    compare(Case::MalformedFirst, false);
}

fn compare(case: Case, repeated: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    let mut argv = vec![
        "--debug",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ];
    fs::write(root.join("malformed.json"), b"{\n").unwrap();
    let (option, first, second, exit, code) = match case {
        Case::RefreshSettings => (
            "--uptodate-settings",
            "missing-a.json",
            "missing-b.json",
            0,
            0,
        ),
        Case::RefreshFilaments => (
            "--uptodate-filaments",
            "missing-a.json",
            "missing-b.json",
            0,
            0,
        ),
        Case::DisabledDownward => {
            argv.push("--downward-check=0");
            (
                "--downward-settings",
                "missing-a.json",
                "malformed.json",
                0,
                0,
            )
        }
        Case::MissingFirst => {
            argv.push("--downward-check");
            (
                "--downward-settings",
                "missing-a.json",
                "malformed.json",
                253,
                -3,
            )
        }
        Case::MalformedFirst => {
            argv.push("--downward-check");
            (
                "--downward-settings",
                "malformed.json",
                "missing-a.json",
                251,
                -5,
            )
        }
    };
    let first_path = root.join(first);
    let second_path = root.join(second);
    let first = first_path.to_str().unwrap();
    let second = second_path.to_str().unwrap();
    let joined = format!("{first};{second}");
    if repeated {
        argv.extend([option, first, "--slice", "0", option, second]);
    } else {
        argv.extend([option, &joined, "--slice", "0"]);
    }
    let argv = argv
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let expected: &[&str] = if exit == 0 {
        &["plate_1.gcode", "result.json"]
    } else {
        &["result.json"]
    };
    let measure = |bin: &Path, engine| {
        let result = run(bin, root, engine, &argv);
        let out = root.join(engine).join("cwd/out");
        assert_eq!(
            result.status.code(),
            Some(exit),
            "{engine} at {root:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(inventory(&out), expected, "{out:?}");
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], code, "{out:?}");
        let gcode = (exit == 0).then(|| normalized_gcode(&out.join("plate_1.gcode")));
        (report, gcode)
    };
    let (native_report, native_gcode) = measure(runner.bin(), "native");
    let (ares_report, ares_gcode) = measure(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(ares_report, native_report, "whole report at {root:?}");
    assert!(ares_gcode == native_gcode, "whole G-code at {root:?}");
}
