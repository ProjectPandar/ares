#![cfg(target_os = "linux")]
//! CLI saved-project recentering against the file bed (`OrcaSlicer.cpp:4377-4443,4602-4713`).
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
const TWO_PLATE: &[u8] =
    include_bytes!("../../../../../tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf");
const AREA_250: &[&str] = &["--printable-area", "0x0,250x0,250x250,0x250"];
const LAYER: &[&str] = &["--layer-height", "0.16", "--wall-loops", "4"];

enum Edit<'a> {
    Json(&'a [(&'a str, Option<&'a str>)]),
    Broken(Broken),
}

enum Broken {
    Truncate,
    RemoveMember,
    Empty,
    Braces,
    List,
    Text,
}

fn variant(source: &[u8], edit: Edit<'_>) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let is_dir = member.is_dir();
        let compression = member.compression();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        let mut skip = false;
        if name == "Metadata/project_settings.config" {
            match edit {
                Edit::Json(changes) => data = apply_json_changes(&data, changes),
                Edit::Broken(Broken::Truncate) => data.truncate(data.len() / 2),
                Edit::Broken(Broken::RemoveMember) => skip = true,
                Edit::Broken(Broken::Empty) => data.clear(),
                Edit::Broken(Broken::Braces) => data = b"{}".to_vec(),
                Edit::Broken(Broken::List) => data = b"[1,2]".to_vec(),
                Edit::Broken(Broken::Text) => data = b"nope".to_vec(),
            }
        }
        if skip {
            continue;
        }
        let options = zip::write::SimpleFileOptions::default().compression_method(compression);
        if is_dir {
            output.add_directory(name, options).unwrap();
        } else {
            output.start_file(name, options).unwrap();
            output.write_all(&data).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn apply_json_changes(data: &[u8], changes: &[(&str, Option<&str>)]) -> Vec<u8> {
    let mut map: Map<String, Value> = serde_json::from_slice(data).unwrap();
    for (key, value) in changes {
        match value {
            Some(value) => {
                map.insert((*key).into(), Value::String((*value).into()));
            }
            None => {
                map.remove(*key);
            }
        }
    }
    serde_json::to_vec(&map).unwrap()
}

type Row = (&'static str, &'static str, Vec<&'static str>);

fn compare_rows(prefix: &str, fixtures: Vec<(&'static str, Vec<u8>)>, rows: &[Row]) {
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
    for (fixture, route, args) in rows {
        let input = &paths.iter().find(|(name, _)| name == fixture).unwrap().1;
        let args: Vec<&str> = args.to_vec();
        let native = observe(
            runner.bin(),
            (&root, &job),
            (fixture, route, "native"),
            &args,
            input,
        );
        let ares = observe(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            (fixture, route, "ares"),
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

fn route_args(route: &str, option: &[&'static str]) -> Vec<&'static str> {
    let mut args = match route {
        "export_3mf" => vec!["--export-3mf", "out/o.3mf", "--outputdir", "out"],
        "export_settings" => vec!["--export-settings", "out/o.json"],
        "export_stl" => vec!["--export-stl", "--outputdir", "out"],
        "export_stls" => vec!["--export-stls", "out"],
        "slice" => vec!["--slice", "0", "--outputdir", "out"],
        _ => panic!("unknown route {route}"),
    };
    args.extend_from_slice(option);
    args
}

#[test]
fn intact_and_missing_exclude_recenter_matches_native() {
    let fixtures = vec![
        ("intact", variant(S, Edit::Json(&[]))),
        (
            "no_exclude",
            variant(S, Edit::Json(&[("bed_exclude_area", None)])),
        ),
    ];
    let rows = vec![
        ("intact", "export_settings", vec![]),
        ("intact", "export_settings", LAYER.to_vec()),
        ("intact", "export_settings", AREA_250.to_vec()),
        ("no_exclude", "export_settings", vec![]),
        ("no_exclude", "export_settings", LAYER.to_vec()),
        ("no_exclude", "export_3mf", LAYER.to_vec()),
        ("no_exclude", "export_3mf", AREA_250.to_vec()),
        ("no_exclude", "slice", vec![]),
        ("no_exclude", "slice", LAYER.to_vec()),
    ];
    let rows: Vec<Row> = rows
        .into_iter()
        .map(|(fixture, route, option)| (fixture, route, route_args(route, &option)))
        .collect();
    compare_rows("first-3mf-recenter-intact-", fixtures, &rows);
}

#[test]
fn broken_project_settings_recenter_matches_native() {
    let fixtures = vec![
        ("bad_json", variant(S, Edit::Broken(Broken::Truncate))),
        ("no_config", variant(S, Edit::Broken(Broken::RemoveMember))),
        ("empty", variant(S, Edit::Broken(Broken::Empty))),
        ("braces", variant(S, Edit::Broken(Broken::Braces))),
        ("list", variant(S, Edit::Broken(Broken::List))),
        ("text", variant(S, Edit::Broken(Broken::Text))),
    ];
    let mut rows = Vec::new();
    for fixture in ["bad_json", "no_config", "empty", "braces", "list", "text"] {
        for route in ["export_3mf", "export_settings", "slice"] {
            for option in [LAYER, AREA_250] {
                rows.push((fixture, route, route_args(route, option)));
            }
        }
    }
    compare_rows("first-3mf-recenter-broken-", fixtures, &rows);
}

#[test]
fn absent_wipe_tower_recenter_matches_native() {
    let no_wipe = [("wipe_tower_x", None), ("wipe_tower_y", None)];
    let no_wipe_no_tower = [
        ("wipe_tower_x", None),
        ("wipe_tower_y", None),
        ("enable_prime_tower", Some("0")),
    ];
    let fixtures = vec![
        ("one_tower", variant(S, Edit::Json(&no_wipe))),
        ("one_no_tower", variant(S, Edit::Json(&no_wipe_no_tower))),
        ("bbl_one_no_tower", variant(BB, Edit::Json(&no_wipe))),
        ("two_tower", variant(TWO_PLATE, Edit::Json(&no_wipe))),
        (
            "two_no_tower",
            variant(TWO_PLATE, Edit::Json(&no_wipe_no_tower)),
        ),
    ];
    let mut rows = Vec::new();
    for fixture in [
        "one_tower",
        "one_no_tower",
        "bbl_one_no_tower",
        "two_tower",
        "two_no_tower",
    ] {
        for route in [
            "export_3mf",
            "export_settings",
            "export_stl",
            "export_stls",
            "slice",
        ] {
            rows.push((fixture, route, route_args(route, &[])));
        }
    }
    rows.push(("one_tower", "export_3mf", route_args("export_3mf", LAYER)));
    compare_rows("first-3mf-recenter-wipe-", fixtures, &rows);
}
