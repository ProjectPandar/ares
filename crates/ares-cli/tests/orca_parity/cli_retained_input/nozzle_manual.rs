#[path = "same_extruder.rs"]
mod same_extruder;

use std::{fs, io::Write, path::Path, process::Command};

use serde_json::{Value, json};

use crate::{artifacts, runner::OrcaRunner};

const INPUT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf");
const HEAD: [&str; 2] = ["--filament-map", "2,2"];
const NOZZLE: [&str; 2] = ["--filament-nozzle-map", "1,2"];
const VOLUME: [&str; 2] = ["--filament-volume-map", "0,0"];
const ALL_MAPS: [&str; 6] = [HEAD[0], HEAD[1], NOZZLE[0], NOZZLE[1], VOLUME[0], VOLUME[1]];

#[test]
fn selecting_one_plate_requires_explicit_nozzle_manual_maps() {
    compare("embedded", "1", INPUT, &[], 254);
}

#[test]
fn selecting_one_plate_requires_the_explicit_extruder_map() {
    compare("missing-head", "1", INPUT, &[NOZZLE, VOLUME].concat(), 254);
}

#[test]
fn selecting_one_plate_requires_the_explicit_nozzle_map() {
    compare("missing-nozzle", "1", INPUT, &[HEAD, VOLUME].concat(), 254);
}

#[test]
fn selecting_one_plate_requires_the_explicit_volume_map() {
    compare("missing-volume", "1", INPUT, &[HEAD, NOZZLE].concat(), 254);
}

#[test]
fn selecting_all_plates_accepts_the_embedded_nozzle_manual_maps() {
    compare("all-plates", "0", INPUT, &[], 0);
}

#[test]
fn selecting_one_plate_accepts_all_explicit_maps() {
    compare("explicit", "1", INPUT, &ALL_MAPS, 0);
}

#[test]
fn the_explicit_nozzle_map_overrides_the_embedded_groups() {
    compare(
        "shared-nozzle",
        "1",
        INPUT,
        &[HEAD, [NOZZLE[0], "1,1"], VOLUME].concat(),
        0,
    );
}

#[test]
fn nozzle_manual_rejects_a_multi_extruder_printer_without_rack_capacity() {
    compare(
        "no-rack",
        "1",
        &with_settings(json!({"extruder_max_nozzle_count": ["1", "1"]})),
        &ALL_MAPS,
        254,
    );
}

#[test]
fn turning_off_the_tower_does_not_remove_the_explicit_map_requirement() {
    compare(
        "tower-off-embedded",
        "1",
        &with_settings(json!({"enable_prime_tower": "0"})),
        &[],
        254,
    );
}

#[test]
fn turning_off_the_tower_keeps_explicit_nozzle_manual_maps_usable() {
    compare(
        "tower-off-explicit",
        "1",
        &with_settings(json!({"enable_prime_tower": "0"})),
        &ALL_MAPS,
        0,
    );
}

fn with_settings(updates: Value) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(INPUT)).unwrap();
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(entry).unwrap();
            settings
                .as_object_mut()
                .unwrap()
                .extend(updates.as_object().unwrap().clone());
            writer
                .start_file(
                    "Metadata/project_settings.config",
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else if entry.name() == "Metadata/model_settings.config"
            && let Some(mode) = updates["filament_map_mode"].as_str()
        {
            use std::io::Read as _;
            let mut xml = String::new();
            let mut entry = entry;
            entry.read_to_string(&mut xml).unwrap();
            let old = "key=\"filament_map_mode\" value=\"Nozzle Manual\"";
            assert_eq!(xml.matches(old).count(), 1);
            let xml = xml.replace(old, &format!("key=\"filament_map_mode\" value=\"{mode}\""));
            writer
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(xml.as_bytes()).unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn compare(label: &str, plate: &str, bytes: &[u8], flags: &[&str], exit: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("nozzle-manual-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, bytes).unwrap();
    let run = |bin: &Path, name: &str| {
        let cwd = root.join(name);
        let out = cwd.join("out");
        fs::create_dir_all(&out).unwrap();
        let result = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .args(["--slice", plate, "--outputdir", "out"])
                .args(flags)
                .arg(&input),
        );
        fs::write(cwd.join("exit"), format!("{:?}\n", result.status.code())).unwrap();
        fs::write(cwd.join("stderr"), &result.stderr).unwrap();
        fs::write(cwd.join("stdout"), &result.stdout).unwrap();
        assert_eq!(result.status.code(), Some(exit), "{cwd:?}");
        let mut files = fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();
        files.sort();
        let (code, message, expected_files) = if exit == 0 {
            (0, "Success.", vec!["plate_1.gcode", "result.json"])
        } else {
            (-2, "Invalid parameters to the slicer.", vec!["result.json"])
        };
        assert_eq!(files, expected_files, "{cwd:?}");
        let report: Value =
            serde_json::from_reader(fs::File::open(out.join("result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], code, "{cwd:?}");
        assert_eq!(report["error_string"], message, "{cwd:?}");
        assert_eq!(
            report["plate_index"],
            plate.parse::<u32>().unwrap(),
            "{cwd:?}"
        );
        if exit != 0 {
            assert!(report.get("sliced_plates").is_none(), "{cwd:?}");
            assert!(result.stderr.is_empty(), "{cwd:?}");
        } else if label == "shared-nozzle" {
            let gcode = fs::read_to_string(out.join("plate_1.gcode")).unwrap();
            assert!(
                gcode
                    .lines()
                    .any(|line| line == "; filament_nozzle_map = 1,1"),
                "{cwd:?}"
            );
        }
    };
    run(runner.bin(), "native");
    run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
}
