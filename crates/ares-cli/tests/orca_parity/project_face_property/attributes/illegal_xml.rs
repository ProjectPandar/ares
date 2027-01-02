//! Expat rejects literal XML 1.0 illegal characters anywhere in a strict member;
//! sub-model relationships keep entries read before the first illegal character.

use crate::runner::native_command::Command;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use super::OrcaRunner;

const SAVED: &[u8] =
    include_bytes!("../../../../../../tests/parity/export-stl-saved-project/saved.3mf");
const MODEL: &str = "3D/3dmodel.model";
const SETTINGS: &str = "Metadata/model_settings.config";
const ROOT_RELS: &str = "_rels/.rels";
const SUB_RELS: &str = "3D/_rels/3dmodel.model.rels";

type Edit = fn(&str, char) -> String;

const CHARS: &[(&str, char)] = &[
    ("nul", '\u{0}'),
    ("soh", '\u{1}'),
    ("bs", '\u{8}'),
    ("vt", '\u{b}'),
    ("ff", '\u{c}'),
    ("so", '\u{e}'),
    ("us", '\u{1f}'),
    ("fffe", '\u{fffe}'),
    ("ffff", '\u{ffff}'),
];

const MODEL_EDITS: &[(&str, Edit)] = &[
    ("attr", |text, bad| {
        replace(text, "<model ", &format!("<model future=\"a{bad}b\" "))
    }),
    ("text", |text, bad| {
        replace(
            text,
            "<metadata name=\"Title\"></metadata>",
            &format!("<metadata name=\"Title\">a{bad}b</metadata>"),
        )
    }),
    ("comment", |text, bad| {
        replace(text, "?>", &format!("?><!--a{bad}b-->"))
    }),
    ("cdata", |text, bad| {
        replace(
            text,
            "<metadata name=\"Title\"></metadata>",
            &format!("<metadata name=\"Title\"><![CDATA[a{bad}b]]></metadata>"),
        )
    }),
    ("pi", |text, bad| {
        replace(text, "?>", &format!("?><?pi a{bad}b?>"))
    }),
    ("name", |text, bad| {
        replace(text, "</resources>", &format!("<a{bad}b/></resources>"))
    }),
];

const SETTINGS_EDITS: &[(&str, Edit)] = &[
    ("attr", |text, bad| {
        replace(text, "<config>", &format!("<config future=\"a{bad}b\">"))
    }),
    ("value", |text, bad| {
        replace(text, "value=\"", &format!("value=\"a{bad}b"))
    }),
    ("text", |text, bad| {
        replace(text, "<config>", &format!("<config>a{bad}b"))
    }),
    ("comment", |text, bad| {
        replace(text, "?>", &format!("?><!--a{bad}b-->"))
    }),
    ("cdata", |text, bad| {
        replace(text, "<config>", &format!("<config><![CDATA[a{bad}b]]>"))
    }),
    ("pi", |text, bad| {
        replace(text, "?>", &format!("?><?pi a{bad}b?>"))
    }),
    ("name", |text, bad| {
        replace(text, "<config>", &format!("<config><a{bad}b/>"))
    }),
];

const ROOT_RELS_EDITS: &[(&str, Edit)] = &[
    ("attr", |text, bad| {
        replace(
            text,
            "<Relationships ",
            &format!("<Relationships future=\"a{bad}b\" "),
        )
    }),
    ("text", |text, bad| {
        replace(
            text,
            "</Relationships>",
            &format!("a{bad}b</Relationships>"),
        )
    }),
    ("comment", |text, bad| {
        replace(text, "?>", &format!("?><!--a{bad}b-->"))
    }),
    ("cdata", |text, bad| {
        replace(
            text,
            "</Relationships>",
            &format!("<![CDATA[a{bad}b]]></Relationships>"),
        )
    }),
    ("pi", |text, bad| {
        replace(text, "?>", &format!("?><?pi a{bad}b?>"))
    }),
    ("name", |text, bad| {
        replace(
            text,
            "</Relationships>",
            &format!("<a{bad}b/></Relationships>"),
        )
    }),
];

const SUB_RELS_EDITS: &[(&str, Edit)] = &[
    ("attr", |text, bad| {
        replace(
            text,
            "<Relationship ",
            &format!("<Relationship future=\"a{bad}b\" "),
        )
    }),
    ("target", |text, bad| {
        replace(text, "Target=\"/", &format!("Target=\"/a{bad}b"))
    }),
    ("text", |text, bad| {
        replace(
            text,
            "</Relationships>",
            &format!("a{bad}b</Relationships>"),
        )
    }),
    ("comment-before", |text, bad| {
        replace(text, "?>", &format!("?><!--a{bad}b-->"))
    }),
    ("comment-after", |text, bad| {
        replace(
            text,
            "</Relationships>",
            &format!("<!--a{bad}b--></Relationships>"),
        )
    }),
    ("pi", |text, bad| {
        replace(text, "?>", &format!("?><?pi a{bad}b?>"))
    }),
    ("name", |text, bad| {
        replace(
            text,
            "</Relationships>",
            &format!("<a{bad}b/></Relationships>"),
        )
    }),
];

fn replace(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "missing anchor {from:?}");
    text.replacen(from, to, 1)
}

fn edit_member(member: &str, edit: Edit, bad: char) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(SAVED)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == member {
            bytes = edit(std::str::from_utf8(&bytes).unwrap(), bad).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn members(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect()
}

fn run(bin: &Path, base: &Path, side: &str) -> (Option<i32>, bool) {
    let cwd = base.join(side);
    fs::create_dir_all(&cwd).unwrap();
    let tmp = cwd.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let app = crate::orca_job_appdir::job_appdir(cwd.join("app"));
    fs::create_dir_all(&app).unwrap();
    fs::copy(base.join("input.3mf"), cwd.join("input.3mf")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &app)
        .env("ORCA_JOB_APPDIR", &app)
        .args(["--export-3mf", "out.3mf", "input.3mf"])
        .output()
        .unwrap();
    (output.status.code(), cwd.join("out.3mf").exists())
}

fn check_case(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) {
    let base = root.join(label);
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("input.3mf"), input).unwrap();
    let (native_code, native_out) = run(runner.bin(), &base, "native");
    let (ares_code, ares_out) = run(Path::new(env!("CARGO_BIN_EXE_ares")), &base, "ares");
    assert_eq!(ares_code, native_code, "exit code differs for {label}");
    assert_eq!(ares_out, native_out, "output presence differs for {label}");
    if native_out {
        assert_eq!(
            members(&base.join("ares/out.3mf")),
            members(&base.join("native/out.3mf")),
            "export differs for {label}"
        );
    }
}

fn check_member(member: &str, edits: &[(&str, Edit)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("illegal-xml");
    for (char_name, bad) in CHARS {
        for (position, edit) in edits {
            let label = format!("{char_name}-{position}");
            check_case(&runner, &root, &label, &edit_member(member, *edit, *bad));
        }
    }
}

#[test]
fn model_illegal_characters_match_native() {
    check_member(MODEL, MODEL_EDITS);
}

#[test]
fn settings_illegal_characters_match_native() {
    check_member(SETTINGS, SETTINGS_EDITS);
}

#[test]
fn root_relationships_illegal_characters_match_native() {
    check_member(ROOT_RELS, ROOT_RELS_EDITS);
}

#[test]
fn submodel_relationships_illegal_characters_match_native() {
    check_member(SUB_RELS, SUB_RELS_EDITS);
}
