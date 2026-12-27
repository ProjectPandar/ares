use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

#[test]
fn regex_replace_octal_hex_control_and_case_escapes_match_native() {
    let raw = concat!(
        ";C1={regex_replace(\"abc\", /(b)/, \"\\\\0101\")}\n",
        ";C2={regex_replace(\"abc\", /(b)/, \"\\\\x41\")}\n",
        ";C3={regex_replace(\"abc\", /(b)/, \"\\\\x{41}\")}\n",
        ";C4={regex_replace(\"abc\", /(b)/, \"\\\\cI\")}\n",
        ";C5={regex_replace(\"abc\", /(b)/, \"\\\\U$1\\\\E$1\")}\n",
        ";C6={regex_replace(\"abc\", /(b)(c)/, \"\\\\u$1$2\")}\n",
        ";C7={regex_replace(\"ABC\", /(B)(C)/, \"\\\\L$1$2\\\\E$1\")}\n",
        ";C8={regex_replace(\"ABC\", /(B)(C)/, \"\\\\l$1$2\")}\n",
        ";C9={regex_replace(\"pla\", /.+/, \"\\\\U$&\")}\n",
        ";C10={regex_replace(\"pla cf\", /([a-z])([a-z]*)/, \"\\\\u$1$2\")}\n",
        ";C11={regex_replace(\"abc\", /(b)/, \"\\\\Ux\\\\E y\")}\n",
        ";C12={regex_replace(\"abc\", /(b)/, \"\\\\1\\\\1\")}\n",
        ";C13={regex_replace(\"abc\", /(b)/, \"\\\\12\")}\n",
        ";C14={regex_replace(\"abc\", /(b)/, \"\\\\101\")}\n",
        ";C15={regex_replace(\"abc\", /(b)/, \"\\\\xZ\")}\n",
        ";C16={regex_replace(\"abc\", /(b)/, \"\\\\x{Z}\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-escapes-",
        |gcode| {
            assert!(gcode.contains("\n;C1=aAc\n"));
            assert!(gcode.contains("\n;C2=aAc\n"));
            assert!(gcode.contains("\n;C3=aAc\n"));
            assert!(gcode.contains("\n;C4=a\tc\n"));
            assert!(gcode.contains("\n;C5=aBbc\n"));
            assert!(gcode.contains("\n;C6=aBc\n"));
            assert!(gcode.contains("\n;C7=AbcB\n"));
            assert!(gcode.contains("\n;C8=AbC\n"));
            assert!(gcode.contains("\n;C9=PLA\n"));
            assert!(gcode.contains("\n;C10=Pla Cf\n"));
            assert!(gcode.contains("\n;C11=aX yc\n"));
            assert!(gcode.contains("\n;C12=abbc\n"));
            assert!(gcode.contains("\n;C13=ab2c\n"));
            assert!(gcode.contains("\n;C14=ab01c\n"));
            assert!(gcode.contains("\n;C15=axZc\n"));
            assert!(gcode.contains("\n;C16=ax{Z}c\n"));
        },
    );
}

#[test]
fn regex_replace_dollar_verbs_named_groups_and_numbers_match_native() {
    let raw = concat!(
        ";D1={regex_replace(\"abc\", /(b)/, \"$MATCH\")}\n",
        ";D2={regex_replace(\"abc\", /(b)/, \"${MATCH}\")}\n",
        ";D3={regex_replace(\"abc\", /(b)/, \"$PREMATCH\")}\n",
        ";D4={regex_replace(\"abc\", /(b)/, \"$POSTMATCH\")}\n",
        ";D5={regex_replace(\"abc\", /(b)/, \"${PREMATCH}-${POSTMATCH}\")}\n",
        ";D6={regex_replace(\"abc\", /(b)/, \"$LAST_PAREN_MATCH\")}\n",
        ";D7={regex_replace(\"abc\", /(b)/, \"$LAST_SUBMATCH_RESULT\")}\n",
        ";D8={regex_replace(\"abc\", /(b)/, \"$^N\")}\n",
        ";D9={regex_replace(\"abc\", /(b)/, \"${^N}\")}\n",
        ";D10={regex_replace(\"abc\", /(?<n>b)/, \"[$+{n}]\")}\n",
        ";D11={regex_replace(\"abc\", /(b)/, \"[$+{n}]\")}\n",
        ";D12={regex_replace(\"abc\", /(b)/, \"$+{x\")}\n",
        ";D13={regex_replace(\"abc\", /(b)/, \"$ 1\")}\n",
        ";D14={regex_replace(\"abc\", /(b)/, \"${ 1}\")}\n",
        ";D15={regex_replace(\"abc\", /(b)/, \"$01\")}\n",
        ";D16={regex_replace(\"abc\", /(b)/, \"${01}\")}\n",
        ";D17={regex_replace(\"abc\", /(b)/, \"$1,000\")}\n",
        ";D18={regex_replace(\"abc\", /(b)/, \"$1000\")}\n",
        ";D19={regex_replace(\"abc\", /(b)/, \"$99999999999\")}\n",
        ";D20={regex_replace(\"abc\", /(b)/, \"$$1\")}\n",
        ";D21={regex_replace(\"abc\", /(b)/, \"$\")}\n",
        ";D22={regex_replace(\"abc\", /(b)/, \"a$\")}\n",
        ";D23={regex_replace(\"abc\", /b/, \"$1\")}\n",
        ";D24={regex_replace(\"abc\", /b/, \"$+\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-verbs-",
        |gcode| {
            assert!(gcode.contains("\n;D1=abc\n"));
            assert!(gcode.contains("\n;D2=abc\n"));
            assert!(gcode.contains("\n;D3=aac\n"));
            assert!(gcode.contains("\n;D4=acc\n"));
            assert!(gcode.contains("\n;D5=aa-cc\n"));
            assert!(gcode.contains("\n;D6=abc\n"));
            assert!(gcode.contains("\n;D7=abc\n"));
            assert!(gcode.contains("\n;D8=abc\n"));
            assert!(gcode.contains("\n;D9=a${^N}c\n"));
            assert!(gcode.contains("\n;D10=a[b]c\n"));
            assert!(gcode.contains("\n;D11=a[]c\n"));
            assert!(gcode.contains("\n;D12=ab{xc\n"));
            assert!(gcode.contains("\n;D13=abc\n"));
            assert!(gcode.contains("\n;D14=abc\n"));
            assert!(gcode.contains("\n;D15=abc\n"));
            assert!(gcode.contains("\n;D16=abc\n"));
            assert!(gcode.contains("\n;D17=ab,000c\n"));
            assert!(gcode.contains("\n;D18=ac\n"));
            assert!(gcode.contains("\n;D19=ac\n"));
            assert!(gcode.contains("\n;D20=a$1c\n"));
            assert!(gcode.contains("\n;D21=a$c\n"));
            assert!(gcode.contains("\n;D22=aa$c\n"));
            assert!(gcode.contains("\n;D23=ac\n"));
            assert!(gcode.contains("\n;D24=ac\n"));
        },
    );
}

#[test]
fn regex_replace_control_escapes_and_trailing_backslash_match_native() {
    let raw = concat!(
        ";N3={regex_replace(\"abc\", /(b)/, \"\\\\\")}\n",
        ";N4={regex_replace(\"abc\", /(b)/, \"\\\\a\\\\f\\\\v\\\\e\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-control-",
        |gcode| {
            assert!(gcode.contains("\n;N3=a\\c\n"));
            assert!(gcode.contains("\n;N4=a\x07\x0c\x0b\x1bc\n"));
        },
    );
}

#[test]
fn regex_replace_nul_truncates_like_native_gcode_writer() {
    let raw = concat!(
        ";N1={regex_replace(\"abc\", /(b)/, \"\\\\0\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-nul-",
        |gcode| {
            assert!(gcode.contains("\n;N1=a"));
            assert!(!gcode.contains(";N1=a\0c"));
            assert!(!gcode.contains(";N1=abc"));
        },
    );
    let raw = concat!(
        ";N2={regex_replace(\"abc\", /(b)/, \"<\\\\0>\")}\n",
        "G90\nM83\n",
    );
    compare(
        start_project(&encode_cstyle(raw)),
        "regex-replace-nul-bracket-",
        |gcode| {
            assert!(gcode.contains("\n;N2=a<"));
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
