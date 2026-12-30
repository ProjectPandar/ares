use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use crate::runner::OrcaRunner;

const CAT: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/two-categories.3mf");
const SAVED: &[u8] =
    include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");
const CUBE: &[u8] =
    include_bytes!("../../../../tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf");
const MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/cli-saved-project-family/machine.json");

#[test]
fn saved_project_missing_printable_area_recenters_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let missing = rewrite(SAVED, |settings| {
        settings.as_object_mut().unwrap().remove("printable_area");
        settings.as_object_mut().unwrap().remove("bed_exclude_area");
    });
    let interrupted = rewrite(SAVED, |settings| {
        settings["layer_height"] = json!([3]);
    });
    let machine = MACHINE.to_vec();
    for (label, input, preset) in [
        (
            "missing-slice",
            missing.as_slice(),
            Some(machine.as_slice()),
        ),
        ("missing-3mf", missing.as_slice(), Some(machine.as_slice())),
        (
            "interrupted-slice",
            interrupted.as_slice(),
            Some(machine.as_slice()),
        ),
        (
            "interrupted-3mf",
            interrupted.as_slice(),
            Some(machine.as_slice()),
        ),
    ] {
        for (route, args) in [
            ("slice", &["--slice", "1", "--outputdir", "out"][..]),
            ("3mf", &["--export-3mf", "out/x.3mf"][..]),
        ] {
            let native = run(&runner, label, (input, preset, route, args));
            let ares = run_ares(label, (input, preset, route, args));
            for key in [
                "printable_area",
                "printable_height",
                "wipe_tower_x",
                "wipe_tower_y",
            ] {
                assert_eq!(ares.get(key), native.get(key), "{label}/{route}: {key}");
            }
            if route == "3mf" {
                assert_eq!(
                    ares.get("transform"),
                    native.get("transform"),
                    "{label}/{route}: transform"
                );
                let original = json!(input_transform(input));
                assert_ne!(
                    native.get("transform"),
                    Some(&original),
                    "{label}/{route}: Native did not recenter"
                );
            } else {
                let value = native["wipe_tower_x"].as_str().unwrap();
                assert!(
                    !value.starts_with("15."),
                    "{label}/{route}: Native did not recenter"
                );
            }
        }
    }
}

#[test]
fn saved_project_single_filament_id_keeps_single_column() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = rewrite(CAT, |settings| {
        settings["filament_settings_id"] = json!(["process"]);
    });
    let mut machine: Value = serde_json::from_slice(MACHINE).unwrap();
    machine["name"] = json!("Loose Ender 3 0.4 nozzle");
    machine["from"] = json!("system");
    let machine = serde_json::to_vec(&machine).unwrap();
    for (label, preset) in [("no-machine", None), ("machine", Some(machine.as_slice()))] {
        let native = run(
            &runner,
            &format!("column-{label}"),
            (&input, preset, "set", &["--export-settings", "out/s.json"]),
        );
        let ares = run_ares(
            &format!("column-{label}"),
            (&input, preset, "set", &["--export-settings", "out/s.json"]),
        );
        for key in [
            "filament_settings_id",
            "filament_is_mixed",
            "inherits_group",
        ] {
            assert_eq!(ares.get(key), native.get(key), "{label}: {key}");
        }
        assert_eq!(
            native["filament_settings_id"],
            json!(["process"]),
            "{label}"
        );
        assert_eq!(native["filament_is_mixed"], json!(["0"]), "{label}");
        assert_eq!(native["inherits_group"], json!(["", "", ""]), "{label}");
    }
}

#[test]
fn saved_project_short_inherits_group_keeps_machine_defaults_and_variant_columns() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let nested = rewrite(CAT, |settings| {
        settings["inherits_group"] = json!([["a", "b"], ["c"]]);
    });
    let native = run(
        &runner,
        "columns-nested",
        (&nested, None, "3mf", &["--export-3mf", "out/x.3mf"]),
    );
    let ares = run_ares(
        "columns-nested",
        (&nested, None, "3mf", &["--export-3mf", "out/x.3mf"]),
    );
    for key in [
        "bbl_use_printhost",
        "default_bed_type",
        "extruder_variant_list",
        "deretract_speed_extruder_change",
        "filament_extruder_variant",
        "filament_self_index",
    ] {
        assert_eq!(ares.get(key), native.get(key), "nested: {key}");
    }
    assert_eq!(native["bbl_use_printhost"], json!("0"));
    assert_eq!(native["filament_self_index"].as_array().unwrap().len(), 4);
    let short = rewrite(CUBE, |settings| {
        settings["inherits_group"] = json!(["a", "b"]);
    });
    let native = run(
        &runner,
        "columns-list",
        (&short, None, "3mf", &["--export-3mf", "out/x.3mf"]),
    );
    let ares = run_ares(
        "columns-list",
        (&short, None, "3mf", &["--export-3mf", "out/x.3mf"]),
    );
    for key in ["bbl_use_printhost", "default_bed_type", "host_type"] {
        assert_eq!(ares.get(key), native.get(key), "list: {key}");
    }
    assert_eq!(native["bbl_use_printhost"], json!("0"));
}

fn run(
    runner: &OrcaRunner,
    label: &str,
    (input, preset, kind, args): (&[u8], Option<&[u8]>, &str, &[&str]),
) -> Value {
    let work = runner.work_dir().join(format!("{label}-native"));
    run_bin(runner.bin(), &work, (input, preset, kind, args))
}

fn run_ares(
    label: &str,
    (input, preset, kind, args): (&[u8], Option<&[u8]>, &str, &[&str]),
) -> Value {
    let work = tempfile::Builder::new()
        .prefix(&format!("saved-bed-columns-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &work,
        (input, preset, kind, args),
    )
}

fn run_bin(
    bin: &Path,
    work: &Path,
    (input, preset, kind, args): (&[u8], Option<&[u8]>, &str, &[&str]),
) -> Value {
    fs::create_dir_all(work.join("out")).unwrap();
    let input_path = work.join("input.3mf");
    fs::write(&input_path, input).unwrap();
    let mut command = Command::new(bin);
    command
        .current_dir(work)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0"])
        .args(args);
    if let Some(preset) = preset {
        let path = work.join("machine.json");
        fs::write(&path, preset).unwrap();
        command.args(["--load-settings", "machine.json"]);
    }
    let output = command.arg(&input_path).output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{work:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let path = if kind == "set" {
        work.join("out/s.json")
    } else {
        work.join("out/x.3mf")
    };
    let mut settings = if kind == "set" {
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()
    } else if kind == "slice" {
        let gcode = fs::read_to_string(work.join("out/plate_1.gcode")).unwrap();
        let mut map = serde_json::Map::new();
        for line in gcode.lines() {
            let Some(rest) = line.strip_prefix("; ") else {
                continue;
            };
            let Some((key, value)) = rest.split_once(" = ") else {
                continue;
            };
            map.entry(key.to_owned()).or_insert_with(|| json!(value));
        }
        Value::Object(map)
    } else {
        let mut zip = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
        let mut config = String::new();
        zip.by_name("Metadata/project_settings.config")
            .unwrap()
            .read_to_string(&mut config)
            .unwrap();
        serde_json::from_str(&config).unwrap()
    };
    if kind == "3mf" {
        let mut zip = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
        let mut model = String::new();
        zip.by_name("3D/3dmodel.model")
            .unwrap()
            .read_to_string(&mut model)
            .unwrap();
        settings["transform"] = json!(transform(&model));
    }
    settings
}

fn input_transform(input: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut model = String::new();
    zip.by_name("3D/3dmodel.model")
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    transform(&model)
}

fn transform(model: &str) -> String {
    let start = model.find("transform=\"").unwrap() + "transform=\"".len();
    let end = model[start..].find('"').unwrap();
    model[start..start + end].to_owned()
}

fn rewrite(input: &[u8], edit: impl Fn(&mut Value)) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            edit(&mut settings);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
