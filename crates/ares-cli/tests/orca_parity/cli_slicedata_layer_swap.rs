//! Loaded slicedata parity for non-monotonic physical layer ids.
#![cfg(target_os = "linux")]

use std::fs;

use serde_json::Value;

use crate::runner::OrcaRunner;

use super::super::super::cli_top_level_slice_actions::MK4;
use super::super::{
    case_root, compare_result, export_cache_named, modified, normalized, repaired, run_bin,
    save_project,
};
use super::write_case;

#[test]
fn slicedata_load_swapped_first_layer_ids_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("swapped-layer-ids");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let bytes = modified(&raw, |value| {
        value["layers"][0]["layer_id"] = Value::from(1);
        value["layers"][1]["layer_id"] = Value::from(0);
    });
    let payload = repaired(&bytes);
    let case_root = root.join("crafted");
    for side in ["native", "ares"] {
        write_case(&case_root.join(side), &saved, &name, &payload);
    }
    let args = [
        "--debug",
        "0",
        "--load-slicedata",
        "cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &case_root.join("native"), &args);
    let ares = run_bin(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root.join("ares"),
        &args,
    );
    assert!(
        native.status.success() && ares.status.success(),
        "swapped layer ids failed: native={} ares={}",
        super::combined(&native),
        super::combined(&ares)
    );
    let native_bytes = fs::read(case_root.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_bytes, "Ares"),
        normalized(&native_bytes, "OrcaSlicer")
    );
    let mut report = Vec::new();
    compare_result(&mut report, &case_root);
    assert!(report.is_empty(), "swapped layer id mismatch: {report:?}");
}
