//! `GCode.cpp:1547,8767,8863,8893`: extrusions only record `m_wipe.path` when
//! the active filament has `wipe` enabled, so switching from a `wipe = 0`
//! filament to a `wipe = 1` filament across a Type 1 prime tower toolchange
//! does not emit a stale wipe before traveling to the tower.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::json;

use crate::{
    golden,
    runner::{OrcaRunner, application, native_api_cli::NativeCase},
};

const BASE: &[u8] = include_bytes!("../../../../../tests/parity/bbl-type1-tower/enabled.3mf");

fn project(filament_wipe: [&str; 3]) -> Vec<u8> {
    assert_eq!(
        crate::runner::native_api_cli::sha(BASE),
        "ab00b9040c3ccc1c10490a220880b87108aed7edd3a19926b8e7967f1287e506"
    );
    let mut reader = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_wipe"] = json!(filament_wipe);
            bytes = serde_json::to_vec_pretty(&settings).unwrap();
        } else if file.name() == "3D/3dmodel.model" {
            let mut model = String::from_utf8(bytes).unwrap();
            for y in [134, 122] {
                let before = format!("1 0 0 0 1 0 0 0 1 128 {y} 5");
                let after = format!("1 0 0 0 1 0 0 0 0.06 128 {y} 0.3");
                assert_eq!(model.matches(&before).count(), 1);
                model = model.replace(&before, &after);
            }
            bytes = model.into_bytes();
        }
        writer
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default()
                    .last_modified_time(zip::DateTime::default())
                    .compression_method(file.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn post_m621_s0a_wipe_count(gcode: &str) -> (usize, usize) {
    let lines: Vec<_> = gcode.lines().collect();
    let mut toolchanges = 0;
    let mut wipes = 0;
    for (idx, &line) in lines.iter().enumerate() {
        if line != "M621 S0A" {
            continue;
        }
        toolchanges += 1;
        for &tail in &lines[idx + 1..] {
            if tail == "; WIPE_START" {
                wipes += 1;
            }
            if (tail.starts_with("G0 ") || tail.starts_with("G1 "))
                && (tail.contains(" X") || tail.contains(" Y"))
                && !tail.contains('E')
            {
                break;
            }
        }
    }
    (toolchanges, wipes)
}

fn check(label: &str, filament_wipe: [&str; 3]) -> usize {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return 0;
    };
    let input = project(filament_wipe);
    let case = NativeCase::slice(&runner, &input, &format!("filament-wipe-guard-{label}-"));
    let (toolchanges, native_post_wipes) = post_m621_s0a_wipe_count(&case.native);
    assert!(
        toolchanges > 0,
        "{label}: expected at least one M621 S0A toolchange in Native output at {:?}",
        case.root
    );
    assert_eq!(
        native_post_wipes, 0,
        "{label}: Native must not emit a wipe between M621 S0A and tower approach at {:?}",
        case.root
    );
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &input,
            ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(case.root.join("ares.api.gcode"), &api).unwrap();
    golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &api)
        .unwrap_or_else(|error| panic!("{label} API: {error}; {:?}", case.root));
    let cli_path = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(cli.status.success(), "{label} CLI at {:?}", case.root);
    let cli_bytes = fs::read(&cli_path).unwrap();
    golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &cli_bytes)
        .unwrap_or_else(|error| panic!("{label} CLI: {error}; {:?}", case.root));
    case.native.matches("\n; WIPE_START\n").count()
}

#[test]
fn disabled_outgoing_filament_wipe_does_not_leak_wipe_path_across_toolchange() {
    let mixed = check("mixed", ["1", "0", "nil"]);
    let both = check("both", ["1", "1", "nil"]);
    if OrcaRunner::from_env().unwrap().is_some() {
        assert!(
            mixed < both,
            "filament_wipe=0 on filament 1 must reduce total wipe blocks ({mixed} vs {both})"
        );
    }
}

#[test]
fn enabled_wipe_on_both_filaments_matches_type1_tower_stream() {
    check("both-control", ["1", "1", "nil"]);
}
