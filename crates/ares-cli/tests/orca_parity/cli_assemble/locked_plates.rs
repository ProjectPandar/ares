//! Saved multi-plate `--assemble` retains pre-assemble plate ownership and
//! locks (`OrcaSlicer.cpp:4911-4936`, `PartPlate.cpp:8374-8406`).

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::{
    case_support::{
        export_3mf::{archive_members, compare_archive_members},
        export_3mf_sliced::compare_sliced_archives,
    },
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

fn lock_plates(input: &[u8], locked: &[usize]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == MODEL_SETTINGS {
            let xml = String::from_utf8(bytes).unwrap();
            bytes = patch_locked(&xml, locked).into_bytes();
        }
        writer
            .start_file(
                name,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn patch_locked(xml: &str, locked: &[usize]) -> String {
    let mut output = String::new();
    let mut rest = xml;
    let mut plate = 0;
    while let Some(open) = rest.find("<plate>") {
        output.push_str(&rest[..open + "<plate>".len()]);
        rest = &rest[open + "<plate>".len()..];
        let close = rest.find("</plate>").unwrap();
        let mut block = rest[..close].to_owned();
        plate += 1;
        if locked.contains(&plate) {
            if block.contains("key=\"locked\"") {
                block = block.replace(
                    "key=\"locked\" value=\"false\"",
                    "key=\"locked\" value=\"true\"",
                );
            } else if let Some(id) = block.find("key=\"plater_id\"") {
                let end = block[id..].find("/>").unwrap() + id + 2;
                block.insert_str(end, "\n    <metadata key=\"locked\" value=\"true\"/>");
            }
        }
        output.push_str(&block);
        output.push_str("</plate>");
        rest = &rest[close + "</plate>".len()..];
    }
    output.push_str(rest);
    output
}

struct AssembleCase<'a> {
    label: &'a str,
    fixture: &'a str,
    locked: &'a [usize],
    args: &'a [&'a str],
    expected_code: i32,
    sliced: bool,
}

fn compare_assemble(runner: &OrcaRunner, case: AssembleCase<'_>) {
    let AssembleCase {
        label,
        fixture,
        locked,
        args,
        expected_code,
        sliced,
    } = case;
    let root = tempfile::Builder::new()
        .prefix(&format!("assemble-locked-{label}-"))
        .tempdir()
        .unwrap();
    let (native_dir, ares_dir) = (root.path().join("native"), root.path().join("ares"));
    let input = lock_plates(&fs::read(parity_fixture(fixture)).unwrap(), locked);
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();
    }
    let native = run_native(runner, &native_dir, args);
    let ares = run_ares(&ares_dir, None, args);
    assert_eq!(
        native.code,
        Some(expected_code),
        "{label}: native exit code"
    );
    assert_eq!(native.stderr, ares.stderr, "{label}: stderr");
    assert_eq!(native.code, ares.code, "{label}: exit code");
    let native_files: Vec<_> = native.files.keys().collect();
    let ares_files: Vec<_> = ares.files.keys().collect();
    assert_eq!(native_files, ares_files, "{label}: output inventory");
    assert_eq!(
        result_comparison_bytes(&native.files["result.json"]),
        result_comparison_bytes(&ares.files["result.json"]),
        "{label}: result.json"
    );
    if native.files.contains_key("out.3mf") {
        let native_3mf = native_dir.join("out/out.3mf");
        let ares_3mf = ares_dir.join("out/out.3mf");
        if sliced {
            compare_sliced_archives(&native_3mf, &ares_3mf);
        } else {
            compare_archive_members(
                &archive_members(&native_3mf),
                &archive_members(&ares_3mf),
                &ares_3mf,
            );
        }
    }
}

#[test]
fn assemble_arrange_keeps_locked_empty_first_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--export-3mf",
        "out.3mf",
        "input.3mf",
    ];
    compare_assemble(
        &runner,
        AssembleCase {
            label: "two-plates-locked-first",
            fixture: "validation/print-bed-two-plates.3mf",
            locked: &[1],
            args: &args,
            expected_code: 0,
            sliced: false,
        },
    );
}

#[test]
fn assemble_arrange_slice_all_refuses_locked_second_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        "input.3mf",
    ];
    compare_assemble(
        &runner,
        AssembleCase {
            label: "two-plates-locked-second-slice",
            fixture: "validation/print-bed-two-plates.3mf",
            locked: &[2],
            args: &args,
            expected_code: 206,
            sliced: false,
        },
    );
}

#[test]
fn assemble_arrange_locked_second_plate_keeps_identity_transform() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--export-3mf",
        "out.3mf",
        "input.3mf",
    ];
    compare_assemble(
        &runner,
        AssembleCase {
            label: "two-plates-locked-second",
            fixture: "validation/print-bed-two-plates.3mf",
            locked: &[2],
            args: &args,
            expected_code: 0,
            sliced: false,
        },
    );
}

#[test]
fn assemble_belt_export_rebuilds_missing_flush_matrix() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--export-3mf",
        "out.3mf",
        "input.3mf",
    ];
    compare_assemble(
        &runner,
        AssembleCase {
            label: "belt-locked-first-export",
            fixture: "belt-brim-fallback/auto-brim-on-both-plates.3mf",
            locked: &[1],
            args: &args,
            expected_code: 0,
            sliced: false,
        },
    );
}

#[test]
fn assemble_belt_slice_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--arrange",
        "1",
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        "input.3mf",
    ];
    compare_assemble(
        &runner,
        AssembleCase {
            label: "belt-locked-second-slice",
            fixture: "belt-brim-fallback/auto-brim-on-both-plates.3mf",
            locked: &[2],
            args: &args,
            expected_code: 0,
            sliced: true,
        },
    );
}
