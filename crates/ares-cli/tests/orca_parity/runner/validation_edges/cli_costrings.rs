use std::{ffi::OsString, fs};

use crate::runner::{OrcaRunner, repo_root};

use super::{SAVED_PROJECT, read_json_map, run_both, work_root};

fn assert_cli_costrings_override_parity(prefix: &str, flag: &str, operand: &str, key: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let input_bytes = fs::read(repo_root().join(SAVED_PROJECT)).unwrap();
    let argv: Vec<OsString> = vec![
        flag.into(),
        operand.into(),
        "--export-settings".into(),
        "out/settings.json".into(),
        "--outputdir".into(),
        "out".into(),
        "input.3mf".into(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &input_bytes).unwrap();
    });
    assert_eq!(native.code, Some(0), "native stderr:\n{}", native.stderr);
    assert_eq!(
        ares.code, native.code,
        "exit code mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    assert_eq!(
        ares.result_json, native.result_json,
        "result.json mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    let native_cfg = read_json_map(&native.cwd.join("out/settings.json"));
    let ares_cfg = read_json_map(&ares.cwd.join("out/settings.json"));
    assert_eq!(
        ares_cfg.get(key),
        native_cfg.get(key),
        "exported {key} mismatch"
    );
}

#[test]
fn cli_filament_start_gcode_with_semicolon_escaped_quotes_and_backslash_matches_native() {
    assert_cli_costrings_override_parity(
        "cli-costrings-fil-gcode-semi-quote-",
        "--filament-start-gcode",
        r#""M104 S200 ; \"hi\" \\path""#,
        "filament_start_gcode",
    );
}

#[test]
fn cli_filament_start_gcode_with_leading_escaped_quote_matches_native() {
    assert_cli_costrings_override_parity(
        "cli-costrings-fil-gcode-lead-quote-",
        "--filament-start-gcode",
        r#""\"hello\" world""#,
        "filament_start_gcode",
    );
}

#[test]
fn cli_post_process_with_semicolon_and_escaped_quotes_matches_native() {
    assert_cli_costrings_override_parity(
        "cli-costrings-post-process-semi-quote-",
        "--post-process",
        r#""/usr/bin/a; \"b\" c""#,
        "post_process",
    );
}
