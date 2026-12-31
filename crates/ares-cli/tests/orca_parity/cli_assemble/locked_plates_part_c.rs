//! Far-away assemble ownership and assembled slice repetitions
//! (`OrcaSlicer.cpp:4911-4936,5626-5677`, `PartPlate.cpp:4785-4850`).

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
};

use super::route_harness::{parity_fixture, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

struct SliceCase<'a> {
    label: &'a str,
    fixture: &'a str,
    args: &'a [&'a str],
    expected_code: i32,
}

fn compare_slice(runner: &OrcaRunner, case: SliceCase<'_>) {
    let SliceCase {
        label,
        fixture,
        args,
        expected_code,
    } = case;
    let root = tempfile::Builder::new()
        .prefix(&format!("assemble-part-c-{label}-"))
        .tempdir()
        .unwrap();
    let (native_dir, ares_dir) = (root.path().join("native"), root.path().join("ares"));
    let input = fs::read(parity_fixture(fixture)).unwrap();
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();
    }
    let native = run_native(runner, &native_dir, args);
    let ares = run_ares(&ares_dir, None, args);
    assert_eq!(native.code, Some(expected_code), "{label}: native exit");
    assert_eq!(native.stderr, ares.stderr, "{label}: stderr");
    assert_eq!(native.code, ares.code, "{label}: exit code");
    let native_files: Vec<_> = native.files.keys().collect();
    let ares_files: Vec<_> = ares.files.keys().collect();
    assert_eq!(native_files, ares_files, "{label}: output inventory");
    for (name, expected) in &native.files {
        if name == "result.json" {
            continue;
        }
        if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(expected, &ares.files[name])
                .unwrap_or_else(|error| panic!("{label} {name}: {error}"));
        } else {
            assert_eq!(ares.files[name], *expected, "{label}: {name}");
        }
    }
}

fn shift_first_build_item_x(input: &[u8], dx: f64) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" {
            bytes = shift_first_item(&String::from_utf8(bytes).unwrap(), dx).into_bytes();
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

fn shift_first_item(model: &str, dx: f64) -> String {
    let item = model.find("<item ").unwrap();
    let marker = "transform=\"";
    let start = item + model[item..].find(marker).unwrap() + marker.len();
    let end = start + model[start..].find('"').unwrap();
    let mut values: Vec<String> = model[start..end]
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    values[9] = format!("{:?}", values[9].parse::<f64>().unwrap() + dx);
    format!("{}{}{}", &model[..start], values.join(" "), &model[end..])
}

fn compare_export_bytes(runner: &OrcaRunner, label: &str, input: &[u8], args: &[&str]) {
    let root = tempfile::Builder::new()
        .prefix(&format!("assemble-part-c-export-{label}-"))
        .tempdir()
        .unwrap();
    let (native_dir, ares_dir) = (root.path().join("native"), root.path().join("ares"));
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), input).unwrap();
    }
    let native = run_native(runner, &native_dir, args);
    let ares = run_ares(&ares_dir, None, args);
    assert_eq!(native.code, Some(0), "{label}: native exit");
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
    let native_3mf = native_dir.join("out/out.3mf");
    let ares_3mf = ares_dir.join("out/out.3mf");
    compare_archive_members(
        &archive_members(&native_3mf),
        &archive_members(&ares_3mf),
        &ares_3mf,
    );
}

#[test]
fn assemble_export_far_object_has_no_owner_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = shift_first_build_item_x(
        &fs::read(parity_fixture("validation/print-bed-multi-used.3mf")).unwrap(),
        5000.0,
    );
    let root = tempfile::Builder::new()
        .prefix("assemble-part-c-far-export-")
        .tempdir()
        .unwrap();
    let (native_dir, ares_dir) = (root.path().join("native"), root.path().join("ares"));
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();
    }
    let args = ["--assemble", "--export-3mf", "out.3mf", "input.3mf"];
    let native = run_native(&runner, &native_dir, &args);
    let ares = run_ares(&ares_dir, None, &args);
    assert_eq!(native.code, Some(0), "far-object-export: native exit");
    assert_eq!(ares.code, Some(0), "far-object-export: ares exit");
    assert_eq!(native.stderr, ares.stderr, "far-object-export: stderr");
    let native_members: BTreeMap<_, _> = archive_members(&native_dir.join("out/out.3mf"))
        .into_iter()
        .collect();
    let ares_members: BTreeMap<_, _> = archive_members(&ares_dir.join("out/out.3mf"))
        .into_iter()
        .collect();
    for name in [
        "3D/3dmodel.model",
        "Metadata/project_settings.config",
        "Metadata/slice_info.config",
        "Metadata/filament_sequence.json",
    ] {
        assert_eq!(
            ares_members[name], native_members[name],
            "far-object-export: {name}"
        );
    }
    let strip_preview = |bytes: &[u8]| {
        String::from_utf8(bytes.to_vec())
            .unwrap()
            .lines()
            .filter(|line| {
                !line.contains("thumbnail_file")
                    && !line.contains("thumbnail_no_light_file")
                    && !line.contains("\"top_file\"")
                    && !line.contains("\"pick_file\"")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let native_settings = strip_preview(&native_members["Metadata/model_settings.config"]);
    let ares_settings = strip_preview(&ares_members["Metadata/model_settings.config"]);
    assert_eq!(
        ares_settings, native_settings,
        "far-object-export: plate ownership"
    );
    assert!(!ares_settings.contains("<model_instance>"));
}

#[test]
fn assemble_slice_repetitions_model_labels_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--slice",
        "1",
        "--repetitions",
        "2",
        "input.3mf",
    ];
    compare_slice(
        &runner,
        SliceCase {
            label: "two-object-labels",
            fixture: "bbl-layer-object-labels/differing-heights.3mf",
            args: &args,
            expected_code: 0,
        },
    );
}

#[test]
fn assemble_slice_repetitions_auto_tower_brim_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--slice",
        "1",
        "--repetitions",
        "2",
        "input.3mf",
    ];
    compare_slice(
        &runner,
        SliceCase {
            label: "three-object-tower",
            fixture: "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf",
            args: &args,
            expected_code: 0,
        },
    );
}

#[test]
fn assemble_slice_repetitions_plate_selected_nozzle_map_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let args = [
        "--assemble",
        "--slice",
        "1",
        "--repetitions",
        "2",
        "input.3mf",
    ];
    compare_slice(
        &runner,
        SliceCase {
            label: "plate-selected-nozzle-map",
            fixture: "nozzle-reader-clearance/two.3mf",
            args: &args,
            expected_code: 0,
        },
    );
}

#[test]
fn assemble_arrange_source_offsets_match_native() {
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
    for (index, fixture) in [
        "belt-placement/ir3-v2-two-part-copies-lateral-one-slot.3mf",
        "plate-loaded-label-first-entry/k1-rotated-scaled.3mf",
    ]
    .into_iter()
    .enumerate()
    {
        let input = fs::read(parity_fixture(fixture)).unwrap();
        let label = format!("assemble-source-offsets-{index}");
        compare_export_bytes(&runner, &label, &input, &args);
    }
}
