use crate::{OrcaRunner, runner::native_command};
use serde_json::{Value, json};
use std::{fs, io::Cursor, process::Command};
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

#[test]
fn regex_replace_requires_literal_regex_pattern() {
    assert_parsing_error(
        "wrong-pattern",
        ";R={regex_replace(\"5\", \"5\", \"x\")}\nG90\nM83\n",
    );
}

#[test]
fn regex_replace_missing_comma_reports_literal_char() {
    assert_parsing_error(
        "missing-comma",
        ";R={regex_replace(\"5\", /5/)}\nG90\nM83\n",
    );
}

fn assert_parsing_error(name: &str, raw: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = tempfile::Builder::new()
        .prefix(&format!("regex-replace-error-{name}-"))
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
    assert_eq!(
        extract_parsing_block(&ares_err),
        extract_parsing_block(&native_err),
        "{name} stderr mismatch"
    );
}

fn extract_parsing_block(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.contains("Parsing error at line"))
        .expect("missing Parsing error line in stderr");
    lines[start..lines.len().min(start + 3)].join("\n")
}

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
