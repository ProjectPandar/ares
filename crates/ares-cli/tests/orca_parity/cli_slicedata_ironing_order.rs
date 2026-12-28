//! Exported fills keep gap fills before ironing fills (`Fill.cpp:1529-1537, 1900-1925`).
#![cfg(target_os = "linux")]

use std::{collections::BTreeMap, fs, path::Path};

use serde_json::Value;

use crate::runner::{OrcaRunner, repo_root};

use super::cli_slicedata_load::{case_root, normalized, run_bin};

const FIXTURES: &[&str] = &[
    "tests/parity/concentric-ironing-order/project.3mf",
    "tests/parity/per-head-retraction-column/x2d_pla_concentric_ironing_auto_map.3mf",
    "tests/parity/per-head-retraction-column/x2d_pla_variant_order_extrusion_speed.3mf",
    "tests/parity/per-head-retraction-column/x2d_pla_variant_order_stream.3mf",
    "tests/parity/printer-variant-order/model-ironing-gyroid.3mf",
];

fn json_objects(root: &Path) -> BTreeMap<String, Value> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Value>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.insert(
                    name,
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn fills(objects: &BTreeMap<String, Value>) -> BTreeMap<String, Vec<Vec<Value>>> {
    let mut out = BTreeMap::new();
    for (name, object) in objects {
        let mut layers = Vec::new();
        for layer in object["layers"].as_array().unwrap() {
            let mut regions = Vec::new();
            for region in layer["layer_regions"].as_array().unwrap() {
                regions.push(region["fills"]["entities"].clone());
            }
            layers.push(regions);
        }
        out.insert(name.clone(), layers);
    }
    out
}

fn export(bin: &Path, cwd: &Path, fixture: &Path) -> (BTreeMap<String, Value>, Vec<u8>) {
    fs::create_dir_all(cwd.join("out/cache")).unwrap();
    fs::write(cwd.join("input.3mf"), fs::read(fixture).unwrap()).unwrap();
    let output = run_bin(
        bin,
        cwd,
        &[
            "--debug",
            "0",
            "--export-slicedata",
            "out/cache",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "input.3mf",
        ],
    );
    assert!(
        output.status.success(),
        "export failed at {cwd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let gcode = fs::read(cwd.join("out/plate_1.gcode")).unwrap();
    (json_objects(&cwd.join("out/cache")), gcode)
}

#[test]
fn slicedata_ironing_follows_thin_fills_and_keeps_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (index, fixture) in FIXTURES.iter().enumerate() {
        let root = case_root(&format!("ironing-order-{index}"));
        let fixture = repo_root().join(fixture);
        let (native, native_gcode) = export(runner.bin(), &root.join("native"), &fixture);
        let (ares, ares_gcode) = export(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &fixture,
        );
        assert_eq!(
            fills(&ares),
            fills(&native),
            "exported fills order differs for {fixture:?}"
        );
        assert_eq!(
            normalized(&ares_gcode, "Ares"),
            normalized(&native_gcode, "OrcaSlicer"),
            "exported G-code differs for {fixture:?}"
        );
    }
}
