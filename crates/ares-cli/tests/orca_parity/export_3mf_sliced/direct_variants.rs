use std::{fs, path::Path};

use serde_json::{Value, json};

use super::{SETTINGS, STL, invoke, read_members, write_inputs};
use crate::OrcaRunner;

const STANDARD: &str = "Direct Drive Standard";
const HIGH_FLOW: &str = "Direct Drive High Flow";

#[test]
fn declared_columns_bound_authored_filament_values() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [native, ares] = export(&runner, |preset| {
        preset["filament_extruder_variant"] = json!([STANDARD]);
        preset["filament_max_volumetric_speed"] = json!(["21", "29"]);
        preset["nozzle_temperature"] = json!(["220", "225"]);
    });
    for (key, expected) in [
        ("filament_self_index", json!(["1"])),
        ("filament_extruder_variant", json!([STANDARD])),
        ("filament_max_volumetric_speed", json!(["21"])),
        ("nozzle_temperature", json!(["220"])),
    ] {
        assert_eq!(native[key], expected, "Native {key}");
        assert_eq!(ares[key], native[key], "Ares {key}");
    }
}

#[test]
fn declared_columns_keep_distinct_values_and_fill_a_short_vector() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [native, ares] = export(&runner, |preset| {
        preset["filament_extruder_variant"] = json!([STANDARD, HIGH_FLOW]);
        preset["filament_max_volumetric_speed"] = json!(["21", "29"]);
        preset["filament_flow_ratio"] = json!(["0.98"]);
    });
    for (key, expected) in [
        ("filament_self_index", json!(["1", "1"])),
        ("filament_extruder_variant", json!([STANDARD, HIGH_FLOW])),
        ("filament_max_volumetric_speed", json!(["21", "29"])),
        ("filament_flow_ratio", json!(["0.98", "0.98"])),
    ] {
        assert_eq!(native[key], expected, "Native {key}");
        assert_eq!(ares[key], native[key], "Ares {key}");
    }
}

#[test]
fn declared_columns_keep_unset_values_by_old_variant_name() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let variants = json!([HIGH_FLOW, STANDARD, "Bowden Standard"]);
    let [native, ares] = export_with_machine(
        &runner,
        |machine| {
            machine["filament_self_index"] = json!(["1", "1"]);
            machine["filament_extruder_variant"] = json!([STANDARD, HIGH_FLOW]);
            machine["pressure_advance"] = json!(["0.02", "0.04"]);
        },
        |filament| {
            filament["filament_extruder_variant"] = variants.clone();
            filament.as_object_mut().unwrap().remove("pressure_advance");
        },
    );
    for (key, expected) in [
        ("pressure_advance", json!(["0.04", "0.02", "0.02"])),
        ("filament_extruder_variant", variants),
        ("filament_self_index", json!(["1", "1", "1"])),
    ] {
        assert_eq!(native[key], expected, "Native {key}");
        assert_eq!(ares[key], native[key], "Ares {key}");
    }
}

#[test]
fn default_columns_follow_declared_filament_variant_count() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [native, ares] = export(&runner, |preset| {
        preset["filament_extruder_variant"] = json!([STANDARD, HIGH_FLOW]);
        preset["nozzle_temperature"] = json!(["220", "225"]);
        preset["filament_diameter"] = json!(["1.75"]);
        let preset = preset.as_object_mut().unwrap();
        for key in ["fan_min_speed", "nozzle_temperature_range_high"] {
            preset.remove(key);
        }
    });
    for (key, expected) in [
        ("filament_self_index", json!(["1", "1"])),
        ("filament_extruder_variant", json!([STANDARD, HIGH_FLOW])),
        ("fan_min_speed", json!(["20", "20"])),
        ("nozzle_temperature_range_high", json!(["240", "240"])),
        ("nozzle_temperature", json!(["220", "225"])),
        ("filament_diameter", json!(["1.75"])),
    ] {
        assert_eq!(native[key], expected, "Native {key}");
        assert_eq!(ares[key], native[key], "Ares {key}");
    }
}

fn export(runner: &OrcaRunner, adjust_filament: impl FnOnce(&mut Value)) -> [Value; 2] {
    export_with_machine(runner, |_| {}, adjust_filament)
}

fn export_with_machine(
    runner: &OrcaRunner,
    adjust_machine: impl FnOnce(&mut Value),
    adjust_filament: impl FnOnce(&mut Value),
) -> [Value; 2] {
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
    }
    write_inputs(&native);
    adjust(&native.join("machine.json"), adjust_machine);
    adjust(&native.join("filament.json"), adjust_filament);
    for file in [STL, "machine.json", "process.json", "filament.json"] {
        fs::copy(native.join(file), ares.join(file)).unwrap();
    }
    let argv = [
        SETTINGS.as_slice(),
        &["--slice", "1", "--export-3mf", "export.3mf", STL],
    ]
    .concat();
    [
        (runner.bin().as_path(), native),
        (Path::new(env!("CARGO_BIN_EXE_ares")), ares),
    ]
    .map(|(bin, cwd)| {
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        let members = read_members(&cwd.join("export.3mf"));
        let settings = members
            .iter()
            .find(|entry| entry.name == "Metadata/project_settings.config")
            .unwrap();
        serde_json::from_slice(&settings.bytes).unwrap()
    })
}

fn adjust(path: &Path, update: impl FnOnce(&mut Value)) {
    let mut value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    update(&mut value);
    fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}
