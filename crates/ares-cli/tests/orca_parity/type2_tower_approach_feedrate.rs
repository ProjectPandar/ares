use std::io::Cursor;

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-approach-feedrate/xplorer-idex.3mf");

fn equal_speed_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut target = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut member).unwrap();
            settings["initial_layer_travel_speed"] = json!(["250", "250"]);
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

fn compare(project: &[u8], label: &str, distinct_speeds: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, label);
    assert!(case.native.contains("\n; physical_extruder_map = 0,1\n"));
    assert!(case.native.contains("\n; wipe_tower_type = type2\n"));
    assert!(case.native.contains("\nT1\n"));
    let (before, _) = case.native.split_once("\n;TYPE:Prime tower\n").unwrap();
    let approach = [
        "G1 X27.981 Y137.981 Z.3 F15000",
        "G1 Z1.3 F12000",
        "G1 X27.981 Y150.5 Z1.3",
        "G1 X40.5 Y150.5 Z.3 F15000",
    ];
    assert_eq!(before.contains(&approach.join("\n")), distinct_speeds);
    case.compare(GenerationMetadata::default());
}

#[test]
fn type2_tower_approach_preserves_stock_xplorer_feedrates() {
    compare(PROJECT, "xplorer-idex-tower-approach-", true);
}

#[test]
fn type2_tower_approach_matches_with_equal_travel_speeds() {
    compare(&equal_speed_project(), "xplorer-idex-equal-travel-", false);
}
