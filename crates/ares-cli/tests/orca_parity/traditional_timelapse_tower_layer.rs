use std::io::Cursor;

use ares_core::GenerationMetadata;
use serde_json::Value;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] = include_bytes!(
    "../../../../tests/parity/traditional-timelapse-tower-layer/a1-mini-two-slots.3mf"
);

fn tower_off_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut target = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut member).unwrap();
            assert_eq!(settings["enable_prime_tower"], "1");
            settings["enable_prime_tower"] = "0".into();
            target
                .start_file(member.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut target, &settings).unwrap();
        } else {
            target.raw_copy_file(member).unwrap();
        }
    }
    target.finish().unwrap().into_inner()
}

fn compare(project: &[u8], label: &str, tower_enabled: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, label);
    assert!(case.native.contains("\nT1\n"));
    let snapshot = case.native.find("\nM971 S11 C10 O0\n").unwrap();
    let bottom_infill = case.native.find("\n; FEATURE: Bottom surface\n").unwrap();
    let tower = case.native.find("\n; WIPE_TOWER_START\n");
    if tower_enabled {
        assert!(bottom_infill < snapshot && snapshot < tower.unwrap());
    } else {
        assert!(snapshot < bottom_infill);
        assert!(tower.is_none());
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn traditional_timelapse_with_tower_runs_at_a1_mini_tower_entry() {
    compare(PROJECT, "a1-mini-traditional-tower-on-", true);
}

#[test]
fn traditional_timelapse_without_tower_precedes_a1_mini_infill() {
    compare(
        &tower_off_project(),
        "a1-mini-traditional-tower-off-",
        false,
    );
}
