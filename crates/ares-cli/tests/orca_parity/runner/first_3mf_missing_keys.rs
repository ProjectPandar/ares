#![cfg(target_os = "linux")]
//! Missing saved-project bed keys and absent wipe-tower positions
//! (`OrcaSlicer.cpp:1899-1921,4248-4259,4377-4443`).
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
const TP: &[u8] = include_bytes!("../../../../../tests/parity/validation/print-bed-two-plates.3mf");
const AREA_250: &[&str] = &["--printable-area", "0x0,250x0,250x250,0x250"];
const AREA_200: &[&str] = &["--printable-area", "0x0,200x0,200x200,0x200"];

fn variant(source: &[u8], remove: &[&str]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
            for key in remove {
                map.remove(*key);
            }
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

type Row = (&'static str, &'static str, Vec<&'static str>);

fn route_args(route: &str, option: &[&'static str]) -> Vec<&'static str> {
    let mut args = match route {
        "slice0" => vec!["--slice", "0", "--outputdir", "out"],
        "slice1" => vec!["--slice", "1", "--outputdir", "out"],
        "export_settings" => vec!["--export-settings", "out/o.json"],
        "export_3mf" => vec!["--export-3mf", "out/o.3mf", "--outputdir", "out"],
        "export_stls" => vec!["--export-stls", "out"],
        _ => panic!("unknown route {route}"),
    };
    args.extend_from_slice(option);
    args
}

fn compare(prefix: &str, fixtures: Vec<(&'static str, Vec<u8>)>, rows: Vec<Row>) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let paths: Vec<(&str, std::path::PathBuf)> = fixtures
        .into_iter()
        .map(|(name, bytes)| {
            let path = inputs.join(format!("{name}.3mf"));
            fs::write(&path, bytes).unwrap();
            (name, path)
        })
        .collect();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    for (fixture, route, option) in &rows {
        let args = route_args(route, option);
        let input = &paths.iter().find(|(name, _)| name == fixture).unwrap().1;
        let native = observe(
            runner.bin(),
            (&root, &job),
            (*fixture, *route, "native"),
            &args,
            input,
        );
        let ares = observe(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            (*fixture, *route, "ares"),
            &args,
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
fn missing_project_bed_keys_match_native() {
    let fixtures = vec![
        ("s_noarea", variant(S, &["printable_area"])),
        ("tp_noex", variant(TP, &["bed_exclude_area"])),
        ("bb_noex", variant(BB, &["bed_exclude_area"])),
        ("bb_noarea", variant(BB, &["printable_area"])),
        ("bb_noh", variant(BB, &["printable_height"])),
    ];
    let rows = vec![
        ("s_noarea", "slice0", vec![]),
        ("s_noarea", "slice1", vec![]),
        (
            "s_noarea",
            "slice0",
            vec![
                "--enable-timelapse",
                "--printable-area",
                "0x0,200x0,200x200,0x200",
            ],
        ),
        ("tp_noex", "export_3mf", vec![]),
        ("tp_noex", "export_stls", vec![]),
        ("bb_noex", "export_3mf", vec![]),
        ("bb_noarea", "slice0", vec![]),
        ("bb_noh", "export_settings", vec![]),
    ];
    compare("first-3mf-missing-keys-", fixtures, rows);
}

#[test]
fn absent_wipe_tower_with_printable_area_matches_native() {
    let fixtures = vec![
        ("bb_notow", variant(BB, &["wipe_tower_x", "wipe_tower_y"])),
        ("tp_notow", variant(TP, &["wipe_tower_x", "wipe_tower_y"])),
    ];
    let mut rows = Vec::new();
    for fixture in ["bb_notow", "tp_notow"] {
        for route in ["slice0", "export_settings", "export_3mf"] {
            rows.push((fixture, route, AREA_250.to_vec()));
        }
    }
    rows.push(("bb_notow", "export_settings", AREA_200.to_vec()));
    compare("first-3mf-absent-tower-", fixtures, rows);
}
