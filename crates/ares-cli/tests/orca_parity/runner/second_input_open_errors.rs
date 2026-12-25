#![cfg(target_os = "linux")]
//! Later positional inputs that fail to open (`OrcaSlicer.cpp:1724-2002`).
use std::{fs, path::Path};

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const SAVED: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const GARBAGE: &[u8] =
    include_bytes!("../../../../../tests/parity/first-3mf-open-errors/garbage.3mf");
const NO_MODEL: &[u8] =
    include_bytes!("../../../../../tests/parity/first-3mf-open-errors/no_model.3mf");
const BAD_XML: &[u8] =
    include_bytes!("../../../../../tests/parity/first-3mf-open-errors/bad_xml.3mf");
const BAD_JSON: &[u8] =
    include_bytes!("../../../../../tests/parity/first-3mf-open-errors/bad_json.3mf");

const ROUTES: &[(&str, &[&str])] = &[
    ("info", &["--info"]),
    ("inspect_mesh", &["--inspect-mesh"]),
    ("export_settings", &["--export-settings", "out/o.json"]),
    (
        "export_3mf",
        &["--export-3mf", "out/o.3mf", "--outputdir", "out"],
    ),
    ("export_stl", &["--export-stl", "--outputdir", "out"]),
    ("slice", &["--slice", "0", "--outputdir", "out"]),
];

const SECONDS: &[(&str, Option<&[u8]>)] = &[
    ("garbage", Some(GARBAGE)),
    ("no_model", Some(NO_MODEL)),
    ("bad_xml", Some(BAD_XML)),
    ("bad_json", Some(BAD_JSON)),
    ("missing", None),
];

#[test]
fn later_input_open_failures_match_native_route_table() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix("second-input-open-errors-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    fs::write(inputs.join("cube.stl"), cube_stl()).unwrap();
    fs::write(inputs.join("saved.3mf"), SAVED).unwrap();
    for (name, bytes) in SECONDS {
        if let Some(bytes) = bytes {
            fs::write(inputs.join(format!("{name}.3mf")), bytes).unwrap();
        }
    }
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    for first in ["cube", "saved"] {
        let first_path = inputs.join(format!(
            "{first}.{}",
            if first == "cube" { "stl" } else { "3mf" }
        ));
        for (second, _) in SECONDS {
            let second_path = inputs.join(format!("{second}.3mf"));
            for (route, args) in ROUTES {
                let fixture = format!("{first}_{second}");
                let paths = [first_path.as_path(), second_path.as_path()];
                let native = observe_inputs(
                    runner.bin(),
                    (&root, &job),
                    (&fixture, route, "native"),
                    args,
                    &paths,
                );
                let ares = observe_inputs(
                    Path::new(env!("CARGO_BIN_EXE_ares")),
                    (&root, &job),
                    (&fixture, route, "ares"),
                    args,
                    &paths,
                );
                assert_eq!(
                    native, ares,
                    "fixture {fixture} route {route} at {:?}",
                    root
                );
            }
        }
    }
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "first": ["cube.stl", "saved.3mf"],
            "seconds": SECONDS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            "routes": ROUTES.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            "mismatches": [],
        }))
        .unwrap(),
    )
    .unwrap();
}

fn cube_stl() -> String {
    let vertices = [
        (0, 0, 0),
        (20, 0, 0),
        (20, 20, 0),
        (0, 20, 0),
        (0, 0, 20),
        (20, 0, 20),
        (20, 20, 20),
        (0, 20, 20),
    ];
    let faces = [
        (0, 2, 1),
        (0, 3, 2),
        (4, 5, 6),
        (4, 6, 7),
        (0, 1, 5),
        (0, 5, 4),
        (1, 2, 6),
        (1, 6, 5),
        (2, 3, 7),
        (2, 7, 6),
        (3, 0, 4),
        (3, 4, 7),
    ];
    let mut stl = String::from("solid c\n");
    for (a, b, c) in faces {
        stl.push_str("facet normal 0 0 0\nouter loop\n");
        for index in [a, b, c] {
            let (x, y, z) = vertices[index];
            stl.push_str(&format!("vertex {x} {y} {z}\n"));
        }
        stl.push_str("endloop\nendfacet\n");
    }
    stl.push_str("endsolid c\n");
    stl
}
