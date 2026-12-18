//! Out-of-range `master_extruder_id` on a single-nozzle printer whose Native
//! path is undefined behavior; Ares reports the typed slicing failure.
#![cfg(target_os = "linux")]

use std::{fs, path::PathBuf, process::Command};

use serde_json::Value;

const INPUT: &[u8] = include_bytes!("../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const ERROR_STRING: &str = "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.";

fn artifact_dir() -> PathBuf {
    let root = std::env::var_os("ARES_PARITY_ARTIFACT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    fs::create_dir_all(&root).unwrap();
    tempfile::Builder::new()
        .prefix("master-extruder-id-oob-")
        .tempdir_in(root)
        .unwrap()
        .keep()
}

fn assert_rejected(master: &str) {
    let root = artifact_dir();
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), INPUT).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--master-extruder-id",
            master,
        ])
        .arg(cwd.join("input.3mf"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(156), "master={master}; {root:?}");
    assert_eq!(
        output.stderr, b"master_extruder_id out of range\n",
        "master={master}; {root:?}"
    );
    assert_eq!(
        output.stdout, b"run found error, return -100, exit...\n",
        "master={master}; {root:?}"
    );
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("panicked"),
        "master={master}; {root:?}"
    );
    assert_eq!(
        fs::read(cwd.join("00000.log")).unwrap(),
        b"found slicing or export error for partplate 1\n",
        "master={master}; {root:?}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100, "master={master}; {root:?}");
    assert_eq!(report["plate_index"], 1, "master={master}; {root:?}");
    assert_eq!(
        report["error_string"], ERROR_STRING,
        "master={master}; {root:?}"
    );
    assert!(
        !cwd.join("out/plate_1.gcode").exists(),
        "master={master}; {root:?}"
    );
    assert!(
        !cwd.join("out/plate_1.gcode.tmp").exists(),
        "master={master}; {root:?}"
    );
}

#[test]
fn master_extruder_id_out_of_range_on_single_nozzle_printer_reports_typed_slicing_error() {
    for master in ["0", "2", "-1", "99"] {
        assert_rejected(master);
    }
}
