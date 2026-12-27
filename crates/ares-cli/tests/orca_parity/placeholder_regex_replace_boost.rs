use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

#[test]
fn regex_replace_boost_perl_default_and_inline_flags() {
    let raw = concat!(
        ";I1={regex_replace(\"Pla PLA pla\", /(?i)pla/, \"PETG\")}\n",
        ";I2={regex_replace(\"AbC abc ABC\", /(?i:ab)C/, \"X\")}\n",
        ";I3={regex_replace(\"AaBb\", /(?i)a(?-i)b/, \"X\")}\n",
        ";S1={regex_replace(\"a\\nb\", /a.b/, \"M\")}\n",
        ";S2={regex_replace(\"a\\nb\", /(?-s)a.b/, \"M\")}\n",
        ";M1={regex_replace(\"foo\\nbar\", /^bar$/, \"X\")}\n",
        ";M2={regex_replace(\"foo\\nbar\", /(?-m)^bar$/, \"X\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-boost-flags-",
        |gcode| {
            assert!(gcode.contains("\n;I1=PETG PETG PETG\n"));
            assert!(gcode.contains("\n;I2=X abc X\n"));
            assert!(gcode.contains("\n;I3=AaBb\n"));
            assert!(gcode.contains("\n;S1=M\n"));
            assert!(gcode.contains("\n;S2=a\nb\n"));
            assert!(gcode.contains("\n;M1=foo\nX\n"));
            assert!(gcode.contains("\n;M2=foo\nbar\n"));
        },
    );
}

#[test]
fn regex_replace_greedy_multidigit_and_dollar_plus_captures() {
    let raw = concat!(
        ";D1={regex_replace(\"ab\", /(a)(b)/, \"$0|$1|$2|$9|$10|$100|${10}|$x\")}\n",
        ";D2={regex_replace(\"abcdefghij\", /(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)/, \"$1|$10|${10}|$11|$99\")}\n",
        ";P1={regex_replace(\"abc\", /(a)(b)(c)/, \"<$+>\")}\n",
        ";P2={regex_replace(\"a\", /(a)|(b)/, \"<$+>\")}\n",
        ";P3={regex_replace(\"a\", /(a)(b)?/, \"<$+>\")}\n",
        ";P4={regex_replace(\"pre[abc]post\", /\\[([a-z]+)\\]/, \"<$+|$$|${1}|$`|$'>\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-dollar-caps-",
        |gcode| {
            assert!(gcode.contains("\n;D1=ab|a|b|||||$x\n"));
            assert!(gcode.contains("\n;D2=a|j|j||\n"));
            assert!(gcode.contains("\n;P1=<c>\n"));
            assert!(gcode.contains("\n;P2=<>\n"));
            assert!(gcode.contains("\n;P3=<>\n"));
            assert!(gcode.contains("\n;P4=pre<abc|$|abc|pre|post>post\n"));
        },
    );
}

#[test]
fn regex_replace_backslash_replacement_escapes() {
    let raw = concat!(
        ";R={regex_replace(\"foo-42\", /([a-z]+)-([0-9]+)/, \"\\\\2:\\\\1|\\\\&|\\\\+|\\\\n;X|\\\\t|\\\\\\\\\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-bs-escapes-",
        |gcode| {
            assert!(gcode.contains("\n;R=42:foo|&|+|\n;X|\t|\\\n"));
        },
    );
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
