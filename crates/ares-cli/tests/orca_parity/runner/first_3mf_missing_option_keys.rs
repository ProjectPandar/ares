#![cfg(target_os = "linux")]
//! Project keys created by `option(key, true)` while loading a saved 3MF
//! (`OrcaSlicer.cpp:1822-1899`), the two-plate wipe-tower footprint check
//! (`Print.cpp:5628-5644`), and the machine-switch `(auto)` process id
//! (`OrcaSlicer.cpp:2660-2702`).
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Map, Value};

use super::first_3mf_open_errors::observe;
use crate::{orca_job_appdir, runner::OrcaRunner};

const S: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const BB: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const TP: &[u8] =
    include_bytes!("../../../../../tests/parity/validation/print-bed-two-plates-min.3mf");
const KEYS: &[&str] = &[
    "printer_model",
    "printer_extruder_variant",
    "print_extruder_variant",
    "upward_compatible_machine",
    "print_compatible_printers",
    "different_settings_to_system",
    "printable_area",
];

fn edit(source: &[u8], change: impl Fn(&mut Map<String, Value>)) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
            change(&mut map);
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn without(source: &[u8], key: &str) -> Vec<u8> {
    edit(source, |map| {
        map.remove(key);
    })
}

fn with_tower(source: &[u8]) -> Vec<u8> {
    edit(source, |map| {
        map.insert("wipe_tower_x".to_owned(), serde_json::json!(["60"]));
        map.insert("wipe_tower_y".to_owned(), serde_json::json!(["220"]));
    })
}

fn compare(prefix: &str, fixtures: Vec<(String, Vec<u8>)>, rows: &[(String, &str, Vec<String>)]) {
    let resources = std::env::var("ARES_ORCA_RESOURCES_DIR").unwrap();
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let link = target.join("resources");
    if !link.exists() {
        std::os::unix::fs::symlink(&resources, &link).unwrap();
    }
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let paths: Vec<(String, std::path::PathBuf)> = fixtures
        .into_iter()
        .map(|(name, bytes)| {
            let path = inputs.join(format!("{name}.3mf"));
            fs::write(&path, bytes).unwrap();
            (name, path)
        })
        .collect();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    for (fixture, route, extra) in rows {
        let mut args: Vec<String> = match *route {
            "slice0" => vec!["--slice", "0", "--outputdir", "out"],
            "slice2" => vec!["--slice", "2", "--outputdir", "out"],
            "export_settings" => vec!["--export-settings", "out/o.json"],
            "export_3mf" => vec!["--export-3mf", "out/o.3mf", "--outputdir", "out"],
            _ => panic!("unknown route {route}"),
        }
        .into_iter()
        .map(str::to_owned)
        .collect();
        args.extend(extra.iter().cloned());
        let input = &paths.iter().find(|(name, _)| name == fixture).unwrap().1;
        let native_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let native = observe(
            runner.bin(),
            (&root, &job),
            (fixture, route, "native"),
            &native_refs,
            input,
        );
        let ares = observe(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            (fixture, route, "ares"),
            &native_refs,
            input,
        );
        assert_eq!(
            native, ares,
            "fixture {fixture} route {route} at {:?}",
            root
        );
    }
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "rows": rows.iter().map(|(fixture, route, _)| format!("{fixture} {route}")).collect::<Vec<_>>(),
            "mismatches": [],
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn missing_loaded_project_option_keys_match_native() {
    let mut fixtures = Vec::new();
    for (base_name, base) in [("s", S), ("bb", BB)] {
        for key in KEYS {
            fixtures.push((format!("{base_name}_no_{key}"), without(base, key)));
        }
    }
    let mut rows = Vec::new();
    for (fixture, _) in &fixtures {
        for route in ["slice0", "export_settings", "export_3mf"] {
            rows.push((fixture.clone(), route, Vec::new()));
        }
    }
    compare("first-3mf-missing-option-keys-", fixtures, &rows);
}

#[test]
fn two_plate_overridden_tower_position_matches_native() {
    compare(
        "first-3mf-two-plate-tower-",
        vec![("tp_tower".to_owned(), with_tower(TP))],
        &[("tp_tower".to_owned(), "slice2", Vec::new())],
    );
}

#[test]
fn machine_switch_process_id_has_no_trailing_comma() {
    let v3 = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../OrcaSlicer/resources/profiles/Creality/machine/Creality Ender-3 V3 0.4 nozzle.json",
    );
    assert!(v3.exists(), "missing machine preset {}", v3.display());
    let extra = vec![
        "--load-settings".to_owned(),
        v3.to_string_lossy().into_owned(),
        "--printable-area".to_owned(),
        "0x0,180x0,180x180,0x180".to_owned(),
    ];
    compare(
        "first-3mf-machine-switch-id-",
        vec![("s".to_owned(), S.to_vec())],
        &[("s".to_owned(), "export_settings", extra)],
    );
}
