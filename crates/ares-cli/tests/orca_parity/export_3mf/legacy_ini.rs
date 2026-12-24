//! Legacy `print_setting_N.config` INI sections and error behavior.
use std::fs;
use std::path::Path;

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, saved_base, zip_members, zip_write};
use crate::native_wall_clock::result_comparison_bytes;

fn with_print_setting(base: &[u8], data: &[u8]) -> Vec<u8> {
    let mut members = zip_members(base);
    members.push(("Metadata/print_setting_1.config".to_owned(), data.to_vec()));
    zip_write(&members)
}

fn run(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    input: &[u8],
) -> (
    std::process::Output,
    std::path::PathBuf,
    std::process::Output,
    std::path::PathBuf,
) {
    let files: &[(&str, &[u8])] = &[("in.3mf", input)];
    let argv = ["--export-3mf", "out.3mf", "in.3mf"];
    let (native, native_dir) = export(&root.join(label), "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &root.join(label),
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    (native, native_dir, ares, ares_dir)
}

#[test]
fn legacy_ini_sections_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("legacy-ini-sections");
    let base = saved_base(&runner, runner.work_dir());
    let cases: &[(&str, &[u8])] = &[
        (
            "section-text",
            b"print_settings_id = P1\nlayer_height = 0.2\n[a] text\n",
        ),
        (
            "twice-empty",
            b"[a]\n[a]\nprint_settings_id = P1\nlayer_height = 0.2\n",
        ),
        (
            "section-option-string",
            b"[print_settings_id]\nkey = 1\nlayer_height = 0.2\n",
        ),
        (
            "unknown-bad-utf8",
            b"print_settings_id = P1\nlayer_height = 0.2\nzzz = \xff\n",
        ),
        (
            "floats-section",
            b"print_settings_id = P1\n[max_layer_height]\nkey = 1\n",
        ),
        (
            "floats-line",
            b"print_settings_id = P1\nmax_layer_height =\n",
        ),
        (
            "bool-section",
            b"print_settings_id = P1\n[enable_support]\nkey = 1\n",
        ),
        ("bool-line", b"print_settings_id = P1\nenable_support =\n"),
    ];
    for (label, bytes) in cases {
        let input = with_print_setting(&base, bytes);
        let (native, native_dir, ares, ares_dir) = run(&runner, &root, label, &input);
        assert!(
            native.status.success(),
            "Native {label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {label}"
        );
        compare_archive_members(
            &archive_members(&native_dir.join("out.3mf")),
            &archive_members(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
    }
}

#[test]
fn legacy_ini_errors_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("legacy-ini-errors");
    let base = saved_base(&runner, runner.work_dir());
    let cases: &[(&str, &[u8], &str)] = &[
        (
            "duplicate",
            b"print_settings_id = P1\nlayer_height = 0.2\nlayer_height = 0.3\n",
            "<unspecified file>(3): duplicate key name",
        ),
        (
            "no-equals",
            b"print_settings_id = P1\nlayer_height 0.2\n",
            "<unspecified file>(2): '=' character not found in line",
        ),
        (
            "empty-key",
            b" = P1\nprint_settings_id = P1\n",
            "<unspecified file>(1): key expected",
        ),
        (
            "unmatched-section",
            b"[foo\nprint_settings_id = P1\n",
            "<unspecified file>(1): unmatched '['",
        ),
        (
            "twice-filled",
            b"[a]\nkey = 1\n[a]\nkey2 = 2\nprint_settings_id = P1\nlayer_height = 0.2\n",
            "<unspecified file>(3): duplicate section name",
        ),
        (
            "section-plain-key",
            b"a = 1\n[a]\nkey = 2\nprint_settings_id = P1\nlayer_height = 0.2\n",
            "<unspecified file>(2): duplicate section name",
        ),
        (
            "section-layer-height",
            b"[layer_height]\nkey = 1\nprint_settings_id = P1\n",
            "Invalid value provided for parameter layer_height:",
        ),
        (
            "line-layer-height",
            b"print_settings_id = P1\nlayer_height =\n",
            "Invalid value provided for parameter layer_height:",
        ),
        (
            "syntax-before-value",
            b"layer_height = \xff\nprint_settings_id P1\n",
            "<unspecified file>(2): '=' character not found in line",
        ),
        (
            "bad-utf8-number",
            b"print_settings_id = P1\nlayer_height = \xff\n",
            "Invalid value provided for parameter layer_height:",
        ),
    ];
    for (label, bytes, detail) in cases {
        let input = with_print_setting(&base, bytes);
        let (native, native_dir, ares, ares_dir) = run(&runner, &root, label, &input);
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "status differs for {label}: Native {:?} Ares {:?}",
            native.status.code(),
            String::from_utf8_lossy(&ares.stderr)
        );
        assert!(!native_dir.join("out.3mf").exists());
        assert!(!ares_dir.join("out.3mf").exists());
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {label}"
        );
        assert!(
            String::from_utf8_lossy(&ares.stderr).contains(detail),
            "Ares stderr missing {detail:?}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert!(
            String::from_utf8_lossy(&native.stderr).contains(detail),
            "Native stderr missing {detail:?}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
    }
}

#[test]
fn legacy_ini_text_non_utf8_is_a_typed_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("legacy-ini-text");
    let base = saved_base(&runner, runner.work_dir());
    for (label, key) in [
        ("notes", "notes"),
        ("print-id", "print_settings_id"),
        ("gcode", "machine_start_gcode"),
    ] {
        let bytes = if key == "print_settings_id" {
            b"print_settings_id = P1\xff\nlayer_height = 0.2\n".to_vec()
        } else {
            let mut bytes =
                format!("print_settings_id = P1\nlayer_height = 0.2\n{key} = ").into_bytes();
            bytes.push(0xff);
            bytes.push(b'\n');
            bytes
        };
        let input = with_print_setting(&base, &bytes);
        let (_native, _native_dir, ares, ares_dir) = run(&runner, &root, label, &input);
        assert_eq!(
            ares.status.code(),
            Some(250),
            "Ares {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert!(!ares_dir.join("out.3mf").exists());
        assert!(
            String::from_utf8_lossy(&ares.stderr).contains("is not valid UTF-8"),
            "Ares {label} stderr: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        let result_bytes = fs::read(ares_dir.join("result.json")).unwrap();
        let result = String::from_utf8_lossy(&result_bytes);
        assert!(
            result.contains("The input model file to the slicer can not be parsed."),
            "result for {label}: {result}"
        );
    }
}
