//! `GCode.cpp:7847`, `1105`, `1673`, `2093`, `2132`, `2158`: mixed sublayer
#![cfg(target_os = "linux")]
//! tool changes by object and wipe tower error texts.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    artifacts, golden,
    runner::{OrcaRunner, native_api_cli::NativeCase},
};

const FIXED: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-split.3mf");
const THREE: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/three-components-split.3mf");
const FIXED_TOWER: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-split-tower.3mf");
const TYPE2_EDGE: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/type2-fit-edge.3mf");
const TYPE2_INTERIOR: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/type2-fit-interior.3mf");
const OVERHANG_OFF: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-overhang-reference-flow/fixed-off.3mf");
const OVERHANG_SPEED: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-overhang-reference-flow/overhang-speed-off.3mf");
const OVERHANG_CAP: &[u8] = include_bytes!(
    "../../../../tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf"
);
const GRID3: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/grid-3-split.3mf");
const GRID4: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/grid-4-split.3mf");
const SINGLE_SLOT: &[u8] = include_bytes!(
    "../../../../tests/parity/mixed-filament-runtime/multi-fixed-single-active-slot.3mf"
);
const TWO_SLOTS: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-fixed-two-slots.3mf");
const GAP_CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf");
const OWNED_GAP: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-owned-gap.3mf");
const UNEQUAL: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-unequal.3mf");
const UNEQUAL_SPLIT: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-unequal-split.3mf");
const GRADIENT_ALL: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient-all.3mf");
const GRADIENT_TOWER: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient-tower.3mf");
const PARTS_TOWER: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/parts-tower.3mf");
const PARTS_TYPE2: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/parts-type2-tower.3mf");
const PARTS_CONTROL_TOWER: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/parts-control-tower.3mf");

fn patch_settings(source: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                config.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn by_object(source: &[u8]) -> Vec<u8> {
    patch_settings(source, &[("print_sequence", json!("by object"))])
}

fn compare_full(label: &str, source: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = by_object(source);
    let case = NativeCase::slice(&runner, &project, &format!("mixed-byobject-{label}-"));
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn by_object_sublayers_repeat_toolchange_without_tower() {
    for (label, source) in [("fixed", FIXED), ("three", THREE)] {
        compare_full(label, source);
    }
}

#[test]
fn by_object_sublayers_repeat_toolchange_with_tower() {
    for (label, source) in [
        ("fixed-tower", FIXED_TOWER),
        ("type2-edge", TYPE2_EDGE),
        ("type2-interior", TYPE2_INTERIOR),
    ] {
        compare_full(label, source);
    }
}

#[test]
fn mixed_overhang_by_object_sublayers_match_native() {
    for (label, source) in [
        ("fixed-off", OVERHANG_OFF),
        ("speed-off", OVERHANG_SPEED),
        ("cap-lifted", OVERHANG_CAP),
    ] {
        compare_full(label, source);
    }
}

#[cfg(target_os = "linux")]
fn compare_arranged(label: &str, source: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = by_object(source);
    let options = ["--arrange=1"];
    let case = NativeCase::slice_live_with_args(
        &runner,
        &project,
        &format!("mixed-byobject-arranged-{label}-"),
        &options,
    );
    let output = case.root.join("ares-out");
    fs::create_dir(&output).unwrap();
    let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(["--slice", "0", "--outputdir"])
        .arg(&output)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "{label}: {:?}", case.root);
    golden::compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

#[cfg(target_os = "linux")]
#[test]
fn arranged_by_object_sublayers_match_native() {
    for (label, source) in [
        ("grid-3-split", GRID3),
        ("grid-4-split", GRID4),
        ("multi-fixed-single-active-slot", SINGLE_SLOT),
        ("multi-fixed-two-slots", TWO_SLOTS),
        ("multi-gap-control", GAP_CONTROL),
        ("multi-owned-gap", OWNED_GAP),
        ("multi-unequal", UNEQUAL),
        ("multi-unequal-split", UNEQUAL_SPLIT),
    ] {
        compare_arranged(label, source);
    }
}

#[cfg(target_os = "linux")]
fn compare_tower_error(label: &str, source: &[u8]) {
    use crate::{case_support::invoke_cli, native_wall_clock::result_comparison_bytes};
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("mixed-byobject-error-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = by_object(source);
    let argv = ["--slice", "0", "--outputdir", "out", "input.3mf"];
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &project).unwrap();
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    assert_eq!(codes, [Some(156), Some(156)], "{label}: {root:?}");
    let native = root.join("native");
    let ares = root.join("ares");
    for channel in ["exit", "stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{label}: {channel}; {root:?}"
        );
    }
    assert_eq!(
        fs::read(native.join("stdout.log")).unwrap(),
        b"run found error, return -100, exit...\n",
        "{label}: {root:?}"
    );
    assert_eq!(
        fs::read(native.join("stderr.log")).unwrap(),
        b"Error: WipeTowerIntegration::append_tcr was asked to do a toolchange it didn't expect.\n",
        "{label}: {root:?}"
    );
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    assert!(
        !native_cwd.join("out/plate_1.gcode").exists(),
        "{label}: {root:?}"
    );
    assert!(
        !ares_cwd.join("out/plate_1.gcode").exists(),
        "{label}: {root:?}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).unwrap(),
        fs::read(native_cwd.join("00000.log")).unwrap(),
        "{label}: log; {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "{label}: result.json; {root:?}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn by_object_mixed_tower_toolchange_errors_match_native() {
    for (label, source) in [
        ("gradient-all", GRADIENT_ALL),
        ("gradient-tower", GRADIENT_TOWER),
        ("parts-tower", PARTS_TOWER),
        ("parts-type2-tower", PARTS_TYPE2),
        ("parts-control-tower", PARTS_CONTROL_TOWER),
    ] {
        compare_tower_error(label, source);
    }
}
