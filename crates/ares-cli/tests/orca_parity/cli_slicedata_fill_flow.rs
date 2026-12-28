//! Exported/loaded slicedata fill flow stores geometric volume per length.
#![cfg(target_os = "linux")]

use std::{collections::BTreeSet, fs, path::Path};

use serde_json::Value;

use crate::runner::OrcaRunner;

use super::cli_slicedata_load::{case_root, normalized, run_bin, save_project, with_settings};
use super::cli_top_level_slice_actions::compare_direct_case;

const FIXTURE: &str = "tests/parity/imex-plate-routing/head-filament-map.3mf";

fn flow_paths(value: &Value, out: &mut BTreeSet<(u64, String, String, String)>) {
    match value {
        Value::Object(map) => {
            if let (Some(role), Some(mm3), Some(width), Some(height)) = (
                map.get("role").and_then(Value::as_u64),
                map.get("mm3_per_mm"),
                map.get("width"),
                map.get("height"),
            ) {
                out.insert((role, mm3.to_string(), width.to_string(), height.to_string()));
            }
            for child in map.values() {
                flow_paths(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                flow_paths(child, out);
            }
        }
        _ => {}
    }
}

fn export_flows(bin: &Path, cwd: &Path, saved: &[u8]) -> BTreeSet<(u64, String, String, String)> {
    fs::create_dir_all(cwd.join("out/cache")).unwrap();
    fs::write(cwd.join("saved.3mf"), saved).unwrap();
    let output = run_bin(
        bin,
        cwd,
        &[
            "--debug",
            "0",
            "--export-slicedata",
            "out/cache",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ],
    );
    assert!(
        output.status.success(),
        "export failed at {cwd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let object = fs::read_dir(cwd.join("out/cache/1"))
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            (path.extension()? == "json").then_some(path)
        })
        .next()
        .expect("exported object cache");
    let value: Value = serde_json::from_slice(&fs::read(object).unwrap()).unwrap();
    let mut paths = BTreeSet::new();
    flow_paths(&value, &mut paths);
    paths
}

#[test]
fn slicedata_fill_role_ratios_stay_out_of_exported_flow() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("fill-role-ratios");
    let saved = save_project(&runner, &root, FIXTURE);
    let saved = with_settings(
        &saved,
        &[
            ("internal_bridge_flow", "1.5"),
            ("bottom_solid_infill_flow_ratio", "1.2"),
        ],
    );
    let native = export_flows(runner.bin(), &root.join("native"), &saved);
    let ares = export_flows(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares"),
        &saved,
    );
    assert_eq!(ares, native, "exported fill flow geometry differs");
    let native_gcode = fs::read(root.join("native/out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_gcode, "Ares"),
        normalized(&native_gcode, "OrcaSlicer"),
        "exported G-code differs"
    );
}

#[test]
fn slicedata_loaded_fill_role_ratios_still_reach_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_case(
        &runner,
        &super::cli_top_level_slice_actions::Case {
            name: "fill-role-ratios-plain",
            fixture: FIXTURE,
            args: &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 0,
            stderr: false,
            prepare: &[],
        },
    );
}
