use std::{fs, path::Path, process::Command};

use ares_core::{ConfigOverrides, PlaterSession};

use super::{
    CROSS_HEAD, assert_grouping, native_export, plate_map_metadata, rewrite_with_plate_metadata,
};
use crate::{OrcaRunner, runner::stages};

const KEYS: [&str; 3] = ["filament_map_mode", "filament_maps", "filament_volume_maps"];
const MANUAL: [Option<&str>; 3] = [Some("Manual"), Some("1 2"), Some("0 0")];

#[test]
fn migrates_the_legacy_auto_plate_mode_on_save() {
    compare_round_trip(
        [Some("Auto"), Some("1 2"), None],
        [Some("Auto For Flush"), Some("1 2"), None],
        ["Auto For Flush", "2,1", "1,0"],
        "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0",
    );
}

#[test]
fn saves_clamped_values_for_loaded_plate_maps() {
    compare_round_trip(
        [Some("Manual"), Some("0 2"), Some("2 3")],
        MANUAL,
        ["Manual", "1,2", "0,1"],
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1",
    );
}

#[test]
fn preserves_canonical_manual_plate_maps_on_save() {
    compare_round_trip(
        MANUAL,
        MANUAL,
        ["Manual", "1,2", "0,1"],
        "; NOZZLE_CHANGE_START OF0 NF1 ON0 NN1",
    );
}

fn compare_round_trip(
    input_fields: [Option<&str>; 3],
    saved_fields: [Option<&str>; 3],
    grouping: [&str; 3],
    marker: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "plate filament map migration requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let metadata: String = KEYS
        .into_iter()
        .zip(input_fields)
        .filter_map(|(key, value)| {
            value.map(|value| format!("    <metadata key=\"{key}\" value=\"{value}\"/>\n"))
        })
        .collect();
    let input = rewrite_with_plate_metadata(CROSS_HEAD, &metadata, true);
    assert_eq!(plate_map_metadata(&input, KEYS), owned_fields(input_fields));
    fs::write(work.join("input.3mf"), &input).unwrap();
    let native = native_export(&runner, work, "input.3mf", "native.3mf");
    let session = PlaterSession::load(input).unwrap();
    let ares = session.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(work.join("ares.3mf"), &ares).unwrap();

    let native_original = native_slice(&runner, "input.3mf", "native-original");
    let native_reopened = native_slice(&runner, "native.3mf", "native-reopened");
    let ares_original = ares_slice(work, "input.3mf", "ares-original");
    let ares_reopened = ares_slice(work, "ares.3mf", "ares-reopened");
    for gcode in [
        &native_original,
        &native_reopened,
        &ares_original,
        &ares_reopened,
    ] {
        assert_grouping(gcode, grouping, &[marker]);
        let volumes: Vec<_> = gcode
            .lines()
            .filter_map(|line| line.strip_prefix("; filament_volume_map = "))
            .collect();
        assert_eq!(volumes, ["0,0"], "{work:?}");
    }

    let expected = owned_fields(saved_fields);
    assert_eq!(
        plate_map_metadata(&native, KEYS),
        expected,
        "Native archive in {work:?}"
    );
    assert_eq!(
        plate_map_metadata(&ares, KEYS),
        expected,
        "Ares archive in {work:?}"
    );
}

fn owned_fields(fields: [Option<&str>; 3]) -> [Vec<String>; 3] {
    fields.map(|field| field.map(str::to_owned).into_iter().collect())
}

fn native_slice(runner: &OrcaRunner, input: &str, output: &str) -> String {
    let work = runner.work_dir();
    fs::create_dir(work.join(output)).unwrap();
    stages::run(
        runner.bin(),
        ["--slice", "0", "--outputdir", output, input].map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap();
    fs::read_to_string(work.join(output).join("plate_1.gcode")).unwrap()
}

fn ares_slice(work: &Path, input: &str, output: &str) -> String {
    fs::create_dir(work.join(output)).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(work)
        .args(["--slice", "0", "--outputdir", output, input])
        .output()
        .unwrap();
    fs::write(work.join(output).join("stderr"), &result.stderr).unwrap();
    assert!(result.status.success(), "{work:?}/{output}: {result:?}");
    fs::read_to_string(work.join(output).join("plate_1.gcode")).unwrap()
}
