#![cfg(target_os = "linux")]
//! Positional input order, admission gates and later-format failures
//! (`OrcaSlicer.cpp:1677-1706,1724-2002`).
use std::{fs, path::Path};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");
const SAVED: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const GARBAGE: &[u8] =
    include_bytes!("../../../../../tests/parity/first-3mf-open-errors/garbage.3mf");
const NOOBJ: &[u8] = include_bytes!("../../../../../tests/parity/first-3mf-open-errors/noobj.3mf");

const ROUTES: &[(&str, &[&str])] = &[
    ("info", &["--info"]),
    ("inspect_mesh", &["--inspect-mesh"]),
    ("inspect_paint", &["--inspect-paint"]),
    ("export_settings", &["--export-settings", "out/o.json"]),
    (
        "export_3mf",
        &["--export-3mf", "out/o.3mf", "--outputdir", "out"],
    ),
    ("export_stl", &["--export-stl", "--outputdir", "out"]),
    ("export_stls", &["--export-stls", "out"]),
    ("strict", &["--strict"]),
    ("slice", &["--slice", "0", "--outputdir", "out"]),
];

fn compare(prefix: &str, fixtures: &[(&str, Option<&[u8]>)], rows: &[(&str, &str, Vec<&str>)]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    for (name, bytes) in fixtures {
        if let Some(bytes) = bytes {
            fs::write(inputs.join(name), bytes).unwrap();
        }
    }
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let mut mismatches = Vec::new();
    for (fixture, route, args) in rows {
        let paths: Vec<std::path::PathBuf> =
            fixture.split('+').map(|name| inputs.join(name)).collect();
        let refs: Vec<&Path> = paths.iter().map(|path| path.as_path()).collect();
        let native = observe_inputs(
            runner.bin(),
            (&root, &job),
            (fixture, route, "native"),
            args,
            &refs,
        );
        let ares = observe_inputs(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            (fixture, route, "ares"),
            args,
            &refs,
        );
        if native != ares {
            mismatches.push(format!(
                "{fixture} {route}\n  native {native:?}\n  ares {ares:?}"
            ));
        }
    }
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "rows": rows.iter().map(|(fixture, route, _)| format!("{fixture} {route}")).collect::<Vec<_>>(),
            "mismatches": mismatches,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        mismatches.is_empty(),
        "{} of {} rows differ at {root:?}:\n{}",
        mismatches.len(),
        rows.len(),
        mismatches.join("\n")
    );
}

fn route(route: &str, extra: &[&'static str]) -> Vec<&'static str> {
    let mut args = ROUTES
        .iter()
        .find(|(name, _)| *name == route)
        .unwrap()
        .1
        .to_vec();
    args.extend_from_slice(extra);
    args
}

fn fixtures() -> Vec<(&'static str, Option<&'static [u8]>)> {
    vec![
        ("cube.stl", Some(CUBE)),
        ("saved.3mf", Some(SAVED)),
        ("garbage.3mf", Some(GARBAGE)),
        ("noobj.3mf", Some(NOOBJ)),
        ("broken.stl", Some(b"not a mesh\n")),
        ("empty.stl", Some(b"")),
        ("garbage.obj", Some(b"nothing\n")),
        ("garbage.amf", Some(b"<amf")),
        ("missing.stl", None),
        ("missing.3mf", None),
    ]
}

#[test]
fn first_failing_input_in_order_matches_native() {
    let fixtures = fixtures();
    let orders = [
        "cube.stl+broken.stl+garbage.3mf",
        "broken.stl+missing.3mf",
        "empty.stl+saved.3mf",
        "missing.stl+garbage.3mf",
    ];
    let mut rows = Vec::new();
    for fixture in orders {
        for (route_name, _) in ROUTES {
            rows.push((fixture, *route_name, route(route_name, &[])));
        }
    }
    compare("second-input-order-", &fixtures, &rows);
}

#[test]
fn clone_object_admission_precedes_input_loading() {
    let fixtures = fixtures();
    let rows = vec![
        (
            "cube.stl+garbage.3mf",
            "slice",
            route("slice", &["--clone-objects", "1"]),
        ),
        (
            "cube.stl+garbage.3mf",
            "slice",
            route("slice", &["--clone-objects", "1,1"]),
        ),
        (
            "cube.stl+cube.stl",
            "slice",
            route("slice", &["--clone-objects", "1"]),
        ),
        (
            "cube.stl+cube.stl",
            "slice",
            route("slice", &["--clone-objects", "1,1"]),
        ),
    ];
    compare("second-input-clone-", &fixtures, &rows);
}

#[test]
fn later_empty_bbl_3mf_and_broken_formats_match_native() {
    let fixtures = fixtures();
    let mut rows = Vec::new();
    for (route_name, _) in ROUTES {
        rows.push(("cube.stl+noobj.3mf", *route_name, route(route_name, &[])));
    }
    for second in ["broken.stl", "empty.stl", "garbage.obj", "garbage.amf"] {
        let fixture: &'static str = match second {
            "broken.stl" => "cube.stl+broken.stl",
            "empty.stl" => "cube.stl+empty.stl",
            "garbage.obj" => "cube.stl+garbage.obj",
            _ => "cube.stl+garbage.amf",
        };
        for (route_name, _) in ROUTES {
            rows.push((fixture, *route_name, route(route_name, &[])));
        }
    }
    compare("second-input-formats-", &fixtures, &rows);
}

/// Only the first file may be a BBL 3MF (`OrcaSlicer.cpp:1762-1766`), whatever the action.
#[test]
fn later_saved_project_is_an_invalid_order_for_every_action() {
    let presets = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json").display().to_string();
    let load = ["--load-settings", &settings, "--load-filaments", &filament];
    let slice = ["--slice", "0", "--outputdir", "out"];
    let actions: [(&str, Vec<&str>); 9] = [
        ("mesh", vec!["--inspect-mesh"]),
        ("paint", vec!["--inspect-paint"]),
        ("strict", vec!["--strict"]),
        ("slice", slice.to_vec()),
        ("arrange", [&slice[..], &["--arrange", "1"]].concat()),
        ("clone", [&slice[..], &["--clone-objects", "1,1"]].concat()),
        ("loaded slice", [&slice[..], &load].concat()),
        (
            "loaded arrange",
            [&slice[..], &load, &["--arrange", "1"]].concat(),
        ),
        (
            "loaded clone",
            [&slice[..], &load, &["--clone-objects", "1,1"]].concat(),
        ),
    ];
    let mut fixtures = fixtures();
    fixtures.push(("UPPER.3MF", Some(SAVED)));
    let mut rows = Vec::new();
    for order in [
        "cube.stl+saved.3mf",
        "cube.stl+UPPER.3MF",
        "cube.stl+saved.3mf+garbage.3mf",
        "saved.3mf+saved.3mf",
    ] {
        for (name, args) in &actions {
            rows.push((order, *name, args.clone()));
        }
    }
    compare("second-input-saved-", &fixtures, &rows);
}
