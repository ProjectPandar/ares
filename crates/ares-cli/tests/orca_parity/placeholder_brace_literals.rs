use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

#[test]
fn closing_brace_inside_string_literal_and_macro_block() {
    let start = concat!(
        ";S={\"{hello}\"}\n",
        ";M={local s = \"{x}\"; s}\n",
        "{if \"a}b\" == \"a}b\"};IF_STR_OK\n{endif}",
        "G90\nM83\n",
    );
    compare(start_project(start), "brace-string-literal-", |gcode| {
        assert!(gcode.contains("\n;S={hello}\n"));
        assert!(gcode.contains("\n;M={x}\n"));
        assert!(gcode.contains("\n;IF_STR_OK\n"));
    });
}

#[test]
fn closing_brace_inside_regex_replace_braced_capture() {
    let start = ";R={regex_replace(\"ab\", /(a)(b)/, \"${2}${1}\")}\nG90\nM83\n";
    compare(start_project(start), "brace-regex-braced-cap-", |gcode| {
        assert!(gcode.contains("\n;R=ba\n"));
    });
}

#[test]
fn closing_brace_inside_regex_quantifier_in_regex_replace() {
    let start = concat!(
        ";Q1={regex_replace(\"1234\", /[0-9]{2}/, \"X\")}\n",
        ";Q2={regex_replace(\"aaabbb\", /a{2,3}/, \"Z\")}\n",
        ";DIV={10 / 2}\n",
        "G90\nM83\n",
    );
    compare(start_project(start), "brace-regex-quantifier-", |gcode| {
        assert!(gcode.contains("\n;Q1=XX\n"));
        assert!(gcode.contains("\n;Q2=Zbbb\n"));
        assert!(gcode.contains("\n;DIV=5\n"));
    });
}

#[test]
fn closing_brace_inside_one_of_regex_quantifier_and_if_directive() {
    let start = concat!(
        ";O={one_of(\"aaa\", /a{3}/)}\n",
        "{if one_of(\"aaa\", /a{3}/)};Q_IF_OK\n{endif}",
        "G90\nM83\n",
    );
    compare(start_project(start), "brace-one-of-quantifier-", |gcode| {
        assert!(gcode.contains("\n;O=true\n"));
        assert!(gcode.contains("\n;Q_IF_OK\n"));
    });
}

#[test]
fn directive_keywords_inside_placeholder_string_literals_are_literal_text() {
    let start = concat!(
        ";A={\"{if true}A{endif}\"}\n",
        ";B={\"{else}\"}\n",
        ";C={\"{endif}\"}\n",
        ";D={\"{if false}X{endif}\"}\n",
        "{if true}",
        "{ \"{else}\" }",
        "Y",
        "{else}N{endif}\n",
        "G90\nM83\n",
    );
    compare(start_project(start), "brace-directive-literal-", |gcode| {
        assert!(gcode.contains("\n;A={if true}A{endif}\n"));
        assert!(gcode.contains("\n;B={else}\n"));
        assert!(gcode.contains("\n;C={endif}\n"));
        assert!(gcode.contains("\n;D={if false}X{endif}\n"));
        assert!(gcode.contains("\n{else}Y\n"));
    });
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
