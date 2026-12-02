use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use std::io::{Cursor, Write};

// Two 10 mm cubes with stock H2C 0.6 mm, Standard process and PLA Basic.
const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");

fn project(with_tower: bool) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            // GCode.cpp:1226,1514–1538: the stock script can omit X, so
            // take the direct return path without scanning an uninitialized axis.
            assert_eq!(config["prime_tower_skip_points"], "1");
            config["prime_tower_skip_points"] = "0".into();
            if !with_tower {
                assert_eq!(config["enable_prime_tower"], "1");
                config["enable_prime_tower"] = "0".into();
            }
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn compare(with_tower: bool, prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project(with_tower), prefix);
    let native = &case.native;
    assert!(native.contains("; prime_tower_skip_points = 0\n"));
    assert!(native.contains("; filament_map = 1,2\n"));
    assert!(native.contains("; filament_nozzle_map = 0,1\n"));
    assert!(native.lines().any(|line| line == "T0"));
    assert!(native.lines().any(|line| line == "T1"));
    let usage = native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .unwrap();
    let (left, right) = usage.split_once(", ").unwrap();
    assert!(left.parse::<f64>().unwrap() > 0.0 && right.parse::<f64>().unwrap() > 0.0);
    assert_eq!(native.contains("; WIPE_TOWER_START\n"), with_tower);
    assert_eq!(
        native.contains("; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1\n"),
        with_tower
    );
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn h2c_manual_type1_wipe_starts_after_reserved_nozzle_depth() {
    compare(true, "h2c-manual-type1-depth-");
}

#[test]
fn h2c_manual_two_head_changes_match_native_without_tower() {
    compare(false, "h2c-manual-without-tower-");
}
