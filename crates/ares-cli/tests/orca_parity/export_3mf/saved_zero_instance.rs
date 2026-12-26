use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::super::export_3mf_sliced::{comparator, invoke};
use super::super::saved_multi_object::check;
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

const TWO_OBJECTS: &str = "tests/parity/planar-cut/align-z-two-objects.3mf";

fn filter_build_items(xml: &str, drop_all: bool) -> String {
    let mut dropped = false;
    xml.lines()
        .filter(|line| {
            if !line.trim_start().starts_with("<item ") {
                return true;
            }
            let keep = !drop_all && dropped;
            dropped = true;
            keep
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn rewrite_build_items(drop_all: bool) -> Vec<u8> {
    let bytes = fs::read(repo_root().join(TWO_OBJECTS)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).unwrap();
        if entry.name() == "3D/3dmodel.model" {
            let xml = String::from_utf8(body).unwrap();
            body = filter_build_items(&xml, drop_all).into_bytes();
        }
        writer
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&body).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn unreferenced_object_in_build_unsliced_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = rewrite_build_items(false);
    check(
        &runner,
        &runner.work_dir().join("zero-inst-unsliced"),
        &input,
    );
}

#[test]
fn unreferenced_object_in_build_sliced_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("zero-inst-sliced");
    let input = rewrite_build_items(false);
    let argv = ["--slice", "1", "--export-3mf", "out.3mf", "input.3mf"];
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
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

#[test]
fn all_build_items_removed_matches_native_failure() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("zero-inst-all-removed");
    let input = rewrite_build_items(true);
    let argv = ["--arrange", "0", "--export-3mf", "out.3mf", "input.3mf"];
    let run = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        let rc = invoke(bin, &cwd, &argv);
        let result = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        (rc, result, cwd.join("out.3mf").exists())
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native, ares, "all-removed failure in {root:?}");
}
