#![cfg(target_os = "linux")]
//! `GCode.cpp:3614-3650,4639,4798`: by object, the tool ordering of the last instance
//! decides whether the planned prime tower is printed. A printed tower makes all copies
//! of the object share their layers.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use ares_core::GenerationMetadata;
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::tool_change_override_wiping::patch_project;
use crate::case_support::cli_no_check::{inventory, run};
use crate::{
    OrcaRunner, artifacts, native_environment, native_wall_clock::result_comparison_bytes,
    runner::native_api_cli::NativeCase,
};

const TOOL_CHANGE: &str = concat!(
    "<custom_gcodes_per_layer><plate><plate_info id=\"1\"/>",
    "<layer top_z=\"2\" type=\"2\" extruder=\"2\" color=\"\" extra=\"\" gcode=\"tool_change\"/>",
    "<mode value=\"MultiAsSingle\"/></plate></custom_gcodes_per_layer>"
);

#[test]
fn by_object_layer_tool_change_leaves_the_planned_tower_out() {
    for (label, base, custom) in [
        (
            "saved-change",
            "tests/parity/session-tool-change-remap-once/x1c-cube-tool-change-after-delete-2-gui.3mf",
            None,
        ),
        (
            "added-change",
            "tests/parity/filament-override-range/base.3mf",
            Some(TOOL_CHANGE),
        ),
    ] {
        let project = patch_project(base, &[("print_sequence", json!("by object"))], custom);
        compare(&project, label, |gcode| {
            assert!(!gcode.contains("Prime tower"), "{label}");
        });
    }
}

#[test]
fn by_object_copies_switch_the_prime_tower_off() {
    for (label, base) in [
        (
            "two-filaments",
            "tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf",
        ),
        (
            "mixed-filament",
            "tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf",
        ),
    ] {
        let project = patch_project(
            base,
            &[
                ("print_sequence", json!("by object")),
                ("extruder_clearance_radius", json!("1")),
                ("extruder_clearance_max_radius", json!("1")),
            ],
            None,
        );
        compare(&with_second_copy(&project), label, |gcode| {
            assert!(!gcode.contains("Prime tower"), "{label}");
            let visits = gcode
                .lines()
                .filter(|line| line.starts_with("; printing object"))
                .map(|line| line.rsplit(' ').next().unwrap())
                .collect::<Vec<_>>();
            let first_copy = visits.iter().position(|copy| *copy == "1").unwrap();
            assert!(
                visits[..first_copy].iter().all(|copy| *copy == "0"),
                "{label}"
            );
            assert!(
                visits[first_copy..].iter().all(|copy| *copy == "1"),
                "{label}"
            );
        });
    }
}

fn with_second_copy(project: &[u8]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(project)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        let (end, copy) = match name.as_str() {
            "3D/3dmodel.model" => (
                "</build>",
                "<item objectid=\"10\" p:UUID=\"00000000-0000-0000-0000-00000000019b\" transform=\"1 0 0 0 1 0 0 0 1 168 128 0\" printable=\"1\" auto_drop=\"1\" />",
            ),
            "Metadata/model_settings.config" => (
                "</plate>",
                "<model_instance><metadata key=\"object_id\" value=\"10\" /><metadata key=\"instance_id\" value=\"1\" /><metadata key=\"identify_id\" value=\"46\" /></model_instance>",
            ),
            _ => ("", ""),
        };
        writer
            .start_file(&name, SimpleFileOptions::DEFAULT)
            .unwrap();
        writer
            .write_all(text.replacen(end, &format!("{copy}{end}"), 1).as_bytes())
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn compare(project: &[u8], label: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, &format!("by-object-tower-{label}-"));
    inspect(&case.native);
    case.compare(GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0));
}

#[test]
fn by_object_planned_tower_on_object_conflict_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("CLI path conflict Native unavailable");
        return;
    };
    let project = patch_project(
        "tests/parity/by-object-prime-tower/tower-on-object.3mf",
        &[
            ("print_sequence", json!("by object")),
            ("enable_prime_tower", json!("1")),
            ("wipe_tower_x", json!(["105.0"])),
            ("wipe_tower_y", json!(["107.0"])),
        ],
        None,
    );
    let root = tempfile::Builder::new()
        .prefix("by-object-tower-on-object-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("tower-on-object.3mf");
    fs::write(&input, &project).unwrap();
    let mut argv: Vec<OsString> = ["--debug", "2", "--outputdir", "out", "--slice", "0"]
        .into_iter()
        .map(OsString::from)
        .collect();
    argv.push(input.into_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    assert_eq!(native.status.code(), Some(155), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
}
