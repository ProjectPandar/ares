use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::super::super::export_3mf_sliced::{comparator, invoke};
use super::super::super::saved_multi_object::check;
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

const NEGATIVE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const ALIGNED: &str = "tests/parity/planar-cut/align-z-two-objects.3mf";

const SAME_CUT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<objects>
 <object id="1">
  <cut_id id="35" check_sum="2" connectors_cnt="1"/>
  <connectors>
   <connector volume_id="0" type="2" r_tolerance="0.25" h_tolerance="0.5"/>
  </connectors>
 </object>
</objects>"#;

fn with_entries(source: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let bytes = fs::read(repo_root().join(source)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).unwrap();
        writer
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&body).unwrap();
    }
    for (name, content) in extra {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check_sliced_export(runner: &OrcaRunner, label: &str, input: &[u8]) {
    let root = runner.work_dir().join(label);
    let argv = ["--slice", "1", "--export-3mf", "out.3mf", "input.3mf"];
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        assert_eq!(
            invoke(bin, &cwd, &argv),
            Some(0),
            "{engine} sliced export failed in {cwd:?}"
        );
        let result = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        (result, comparator::read_members(&cwd.join("out.3mf")))
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native.0, ares.0, "slice report in {root:?}");
    comparator::compare_members(native.1, ares.1);
}

fn check_load_failure(runner: &OrcaRunner, label: &str, input: &[u8], argv: &[&str]) {
    let root = runner.work_dir().join(label);
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        let rc = invoke(bin, &cwd, argv);
        let result = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        (rc, result, cwd.join("out.3mf").exists())
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(
        native, ares,
        "load failure mismatch for {argv:?} in {root:?}"
    );
}

#[test]
fn empty_cut_information_unsliced_and_sliced_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = with_entries(NEGATIVE, &[("Metadata/cut_information.xml", b"")]);
    check(
        &runner,
        &runner.work_dir().join("cut-empty-unsliced"),
        &input,
    );
    check_sliced_export(&runner, "cut-empty-sliced", &input);
}

#[test]
fn malformed_cut_information_xml_fails_at_load_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = with_entries(
        NEGATIVE,
        &[("Metadata/cut_information.xml", b"<objects><broken")],
    );
    check_load_failure(
        &runner,
        "cut-malformed-export",
        &input,
        &["--arrange", "0", "--export-3mf", "out.3mf", "input.3mf"],
    );
    check_load_failure(
        &runner,
        "cut-malformed-slice1",
        &input,
        &["--slice", "1", "input.3mf"],
    );
    check_load_failure(
        &runner,
        "cut-malformed-slice-export",
        &input,
        &["--slice", "1", "--export-3mf", "out.3mf", "input.3mf"],
    );
}

#[test]
fn cut_information_without_objects_root_fails_at_load_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = with_entries(
        NEGATIVE,
        &[(
            "Metadata/cut_information.xml",
            b"<?xml version=\"1.0\"?><other/>",
        )],
    );
    check_load_failure(
        &runner,
        "cut-no-objects-export",
        &input,
        &["--arrange", "0", "--export-3mf", "out.3mf", "input.3mf"],
    );
    check_load_failure(
        &runner,
        "cut-no-objects-slice1",
        &input,
        &["--slice", "1", "input.3mf"],
    );
}

#[test]
fn duplicate_case_insensitive_cut_information_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = with_entries(
        ALIGNED,
        &[
            ("Metadata/cut_information.xml", SAME_CUT.as_bytes()),
            ("Metadata/CUT_INFORMATION.XML", SAME_CUT.as_bytes()),
        ],
    );
    check(&runner, &runner.work_dir().join("cut-dup-unsliced"), &input);
    check_sliced_export(&runner, "cut-dup-sliced", &input);
}
