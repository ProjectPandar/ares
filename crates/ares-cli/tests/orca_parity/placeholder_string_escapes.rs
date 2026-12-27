use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, native_command},
};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::{fs, io::Cursor, process::Command};
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

#[test]
fn valid_string_escapes_and_skipped_ternary_match_native() {
    let raw = concat!(
        ";S={\"L1\\n;L2\\r\\n;q=\\\"ok\\\" bs=\\\\\"}\n",
        ";R={regex_replace(\"a,b,c\", /,/, \"\\n;\")}\n",
        ";M1={one_of(\"foo\\nbar\", /foo\\nbar/)}\n",
        "{if false};SKIP={\"\\t\"}\n{endif}",
        ";T={false ? \"\\t\" : \"ok\"}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "string-escapes-valid-",
        |gcode| {
            assert!(gcode.contains("\n;S=L1\n;L2\r\n;q=\"ok\" bs=\\\n"));
            assert!(gcode.contains("\n;R=a\n;b\n;c\n"));
            assert!(gcode.contains("\n;M1=true\n"));
            assert!(gcode.contains("\n;T=ok\n"));
        },
    );
}

#[test]
fn invalid_string_escapes_match_native_exit_and_caret() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases = [
        ("tab", ";S={\"a\\tb\"}\nG90\nM83\n"),
        ("digit1", ";S={\"\\1\"}\nG90\nM83\n"),
        ("zero", ";S={\"\\0\"}\nG90\nM83\n"),
        ("letter_a", ";S={\"\\a\"}\nG90\nM83\n"),
        ("slash", ";S={\"\\/\"}\nG90\nM83\n"),
        (
            "non_shortcircuit_and",
            ";R={false and (\"\\t\" == \"x\")}\nG90\nM83\n",
        ),
    ];
    for (name, raw) in cases {
        assert_invalid_escape(&runner, name, raw);
    }
}

fn assert_invalid_escape(runner: &OrcaRunner, name: &str, raw: &str) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("string-escape-invalid-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let input = dir.path().join("input.3mf");
    let native_out = dir.path().join("native");
    let ares_out = dir.path().join("ares");
    fs::create_dir_all(&native_out).unwrap();
    fs::create_dir_all(&ares_out).unwrap();
    fs::write(&input, start_project(&encode_cstyle(raw))).unwrap();

    let mut native_cmd = Command::new(runner.bin());
    native_cmd
        .args(["--slice", "0", "--outputdir"])
        .arg(&native_out)
        .arg(&input);
    let native = native_command::run(&mut native_cmd, dir.path());
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&ares_out)
        .arg(&input)
        .output()
        .unwrap();

    let native_err = String::from_utf8_lossy(&native.stderr);
    let ares_err = String::from_utf8_lossy(&ares.stderr);
    assert_eq!(native.status.code(), Some(156), "{name}: {native_err}");
    assert_eq!(ares.status.code(), Some(156), "{name}: {ares_err}");
    let expected = extract_parsing_block(&native_err);
    let actual = extract_parsing_block(&ares_err);
    assert_eq!(actual, expected, "{name} stderr mismatch");
}

fn extract_parsing_block(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.contains("Parsing error at line"))
        .expect("missing Parsing error line in stderr");
    lines[start..lines.len().min(start + 3)].join("\n")
}

/// Encodes a template string using `ConfigOptionString::serialize` (`\\`, `\n`,
/// `\r`) so `ConfigOptionString::deserialize` (`unescape_string_cstyle`) feeds
/// `raw` verbatim to `PlaceholderParser`.
fn encode_cstyle(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn start_project(start: &str) -> Vec<u8> {
    rewrite(CONTROL, |config| {
        config["machine_start_gcode"] = json!(start);
    })
}

fn compare(project: Vec<u8>, label: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, label);
    inspect(&case.native);
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn rewrite(source: &[u8], mut update: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut config: Value = serde_json::from_reader(entry).unwrap();
        update(&mut config);
        output
            .start_file(
                "Metadata/project_settings.config",
                SimpleFileOptions::DEFAULT,
            )
            .unwrap();
        serde_json::to_writer(&mut output, &config).unwrap();
    }
    output.finish().unwrap().into_inner()
}
