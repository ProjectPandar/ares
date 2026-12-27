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
fn regex_match_boost_flags_full_match_and_one_of_match_native() {
    let raw = concat!(
        ";M1={\"a\\nb\" =~ /a$.^b/}\n",
        ";M2={\"a\\nb\" =~ /a.b/}\n",
        ";M3={\"a\\nb\" =~ /a\\nb/}\n",
        ";M4={\"A\" =~ /(?i)a/}\n",
        ";M5={\"a\\nb\" =~ /(?-s)a.b/}\n",
        ";M6={one_of(\"a\\nb\", /a$.^b/)}\n",
        ";M7={one_of(\"a\\nb\", /a.b/)}\n",
        ";M8={one_of(\"A\", /(?i)a/)}\n",
        ";M9={\"a\\nb\" !~ /a$.^b/}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-match-flags-",
        |gcode| {
            assert!(gcode.contains("\n;M1=true\n"));
            assert!(gcode.contains("\n;M2=true\n"));
            assert!(gcode.contains("\n;M3=true\n"));
            assert!(gcode.contains("\n;M4=true\n"));
            assert!(gcode.contains("\n;M5=false\n"));
            assert!(gcode.contains("\n;M6=true\n"));
            assert!(gcode.contains("\n;M7=true\n"));
            assert!(gcode.contains("\n;M8=true\n"));
            assert!(gcode.contains("\n;M9=false\n"));
        },
    );
}

#[test]
fn regex_match_left_type_and_compile_errors_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_parsing_error(
        &runner,
        "left-type",
        ";R={5 =~ /5/}\nG90\nM83\n",
        |native, ares| assert_eq!(ares, native),
    );
    assert_parsing_error(
        &runner,
        "compile-failure",
        ";R={\"a\" =~ /(/}\nG90\nM83\n",
        |native, ares| {
            assert_eq!(strip_boost_detail(&ares), strip_boost_detail(&native));
        },
    );
}

fn strip_boost_detail(block: &str) -> String {
    let mut lines = block.lines();
    let first = lines.next().unwrap_or("");
    let prefix = match first.find("Regular expression compilation failed:") {
        Some(index) => &first[..index + "Regular expression compilation failed".len()],
        None => first,
    };
    std::iter::once(prefix.to_owned())
        .chain(lines.map(str::to_owned))
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_parsing_error(
    runner: &OrcaRunner,
    name: &str,
    raw: &str,
    check: impl FnOnce(&str, &str),
) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("regex-match-error-{name}-"))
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
    let native_block = extract_parsing_block(&native_err);
    let ares_block = extract_parsing_block(&ares_err);
    check(&native_block, &ares_block);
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
