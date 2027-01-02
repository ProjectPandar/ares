#![cfg(target_os = "linux")]
//! Upstream CreatePresetsDialog helper parity (`ARES_ORCA_CREATE_PRESETS_PROBE_BIN`).

use std::process::Command;

use ares_core::{all_digits, filament_create_id, filament_create_name, remove_special_key};
use serde_json::{Value, json};

pub(super) fn probe_bin() -> Option<std::path::PathBuf> {
    crate::native_environment::binary("ARES_ORCA_CREATE_PRESETS_PROBE_BIN")
}

pub(super) fn run_probe(bin: &std::path::Path, input: &Value) -> Value {
    let root = crate::artifacts::root_from_env().unwrap();
    let dir = tempfile::Builder::new()
        .prefix("create-presets-probe-")
        .tempdir_in(root)
        .unwrap();
    let path = dir.path().join("input.json");
    std::fs::write(&path, serde_json::to_vec(input).unwrap()).unwrap();
    let output = Command::new(bin).arg(&path).output().unwrap();
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .rev()
        .find(|line| !line.is_empty())
        .unwrap_or("");
    serde_json::from_str(line)
        .unwrap_or_else(|error| panic!("probe stdout is not JSON ({error}): {stdout:?}"))
}

#[test]
fn create_helpers_match_upstream() {
    let Some(bin) = probe_bin() else {
        return;
    };
    for (vendor, serial, kind) in [
        ("Acme", "Pro", "PLA"),
        ("  Acme\t", " Pro;", "PLA-AERO"),
        ("123", "Silk", "PETG"),
    ] {
        let actual = run_probe(
            &bin,
            &json!({"command": "helpers", "vendor": vendor, "serial": serial, "type": kind}),
        );
        let clean_vendor = remove_special_key(vendor);
        let clean_serial = remove_special_key(serial);
        let ty = if kind == "PLA-AERO" { "PLA Aero" } else { kind };
        assert_eq!(actual["vendor"], clean_vendor);
        assert_eq!(actual["serial"], clean_serial);
        assert_eq!(actual["digits"], all_digits(&clean_vendor));
        assert_eq!(
            actual["name"],
            format!("{clean_vendor} {ty} {clean_serial}")
        );
        assert_eq!(
            actual["name"],
            filament_create_name(&clean_vendor, kind, &clean_serial)
        );
        let expected_md5 = actual["md5"].as_str().unwrap();
        assert_eq!(expected_md5.len(), 32);
        assert!(expected_md5.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let id = filament_create_id(
            "{\"vendors\":[],\"imports\":[]}",
            "",
            actual["name"].as_str().unwrap(),
            String::new,
        )
        .unwrap();
        assert_eq!(id, format!("P{}", &expected_md5[..7]));
        assert_eq!(actual["nozzle"], "0.6");
    }
}

mod clone_compare;
mod compare;
mod custom_compare;
mod diff;
mod printer_page2_compare;
