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
fn regex_literal_braces_and_class_operators_match_native() {
    let raw = concat!(
        ";E1={regex_replace(\"a{b\", /a{/, \"X\")}\n",
        ";E2={regex_replace(\"a{b}\", /{b}/, \"X\")}\n",
        ";E3={regex_replace(\"aaa\", /a{,2}/, \"#\")}\n",
        ";E4={regex_replace(\"a[b\", /[a[]/, \"#\")}\n",
        ";E5={regex_replace(\"a&&b\", /[a&&b]/, \"#\")}\n",
        ";E6={regex_replace(\"a~~b\", /[a~~b]/, \"#\")}\n",
        ";E7={regex_replace(\"aaa\", /a{2}/, \"#\")}\n",
        ";E8={\"a\" =~ /a{/}\n",
        ";E9={\"a{\" =~ /a{/}\n",
        ";E10={one_of(\"aaa\", /a{3}/)}\n",
        ";E11={regex_replace(\"a{b}\", /\\{b\\}/, \"X\")}\n",
        ";E12={regex_replace(\"ab12\", /[[:digit:]]+/, \"#\")}\n",
        ";E13={regex_replace(\"ab12\", /[[:alpha:]]/, \"#\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-engine-differences-",
        |gcode| {
            assert!(gcode.contains("\n;E1=Xb\n"));
            assert!(gcode.contains("\n;E2=aX\n"));
            assert!(gcode.contains("\n;E3=aaa\n"));
            assert!(gcode.contains("\n;E4=##b\n"));
            assert!(gcode.contains("\n;E5=####\n"));
            assert!(gcode.contains("\n;E6=####\n"));
            assert!(gcode.contains("\n;E7=#a\n"));
            assert!(gcode.contains("\n;E8=false\n"));
            assert!(gcode.contains("\n;E9=true\n"));
            assert!(gcode.contains("\n;E10=true\n"));
            assert!(gcode.contains("\n;E11=aX\n"));
            assert!(gcode.contains("\n;E12=ab#\n"));
            assert!(gcode.contains("\n;E13=##12\n"));
        },
    );
}

#[test]
fn regex_double_dash_class_range_fails_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let raw = ";E={regex_replace(\"a--b\", /[a--b]/, \"#\")}\nG90\nM83\n";
    let dir = tempfile::Builder::new()
        .prefix("regex-engine-dash-")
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
    assert_eq!(native.status.code(), Some(156), "{native_err}");
    assert_eq!(ares.status.code(), Some(156), "{ares_err}");
    assert_eq!(
        strip_boost_detail(&extract_parsing_block(&ares_err)),
        strip_boost_detail(&extract_parsing_block(&native_err))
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
