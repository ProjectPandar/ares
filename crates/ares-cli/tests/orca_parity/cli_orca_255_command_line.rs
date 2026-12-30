#![cfg(target_os = "linux")]
//! OrcaSlicer v2.5.5 command-line configuration and plate preparation.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::{
    OrcaRunner, artifacts,
    case_support::cli_compatible_expression_group::stage_installed_cli,
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
};

#[path = "cli_orca_255_command_line/bed_bundle.rs"]
mod bed_bundle;
#[path = "cli_orca_255_command_line/bed_order.rs"]
mod bed_order;
#[path = "cli_orca_255_command_line/bed_vendor_order.rs"]
mod bed_vendor_order;
#[path = "cli_orca_255_command_line/nozzle_plate.rs"]
mod nozzle_plate;
#[path = "cli_orca_255_command_line/plates.rs"]
mod plates;
#[path = "cli_orca_255_command_line/standalone.rs"]
mod standalone;

pub(super) struct Case {
    root: PathBuf,
}

impl Case {
    pub(super) fn new(label: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("orca-255-cli-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        Self { root }
    }

    pub(super) fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    pub(super) fn write_json(&self, name: &str, value: &Value) -> PathBuf {
        self.write(name, serde_json::to_string(value).unwrap().as_bytes())
    }

    pub(super) fn compare(&self, argv: &[OsString], expect_ok: bool) -> (PathBuf, PathBuf) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            panic!("ARES_ORCA_BIN required for this parity test")
        };
        let native = run(runner.bin(), &self.root, "native", argv);
        let ares = run(&stage_installed_cli(&self.root), &self.root, "ares", argv);
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "exit mismatch; stderr native={} ares={}; {:?}",
            String::from_utf8_lossy(&native.stderr),
            String::from_utf8_lossy(&ares.stderr),
            self.root
        );
        assert_eq!(native.status.success(), expect_ok, "{:?}", self.root);
        assert_eq!(
            ares.stdout, native.stdout,
            "stdout mismatch; {:?}",
            self.root
        );
        assert_eq!(
            ares.stderr, native.stderr,
            "stderr mismatch; {:?}",
            self.root
        );
        let observe = |engine: &str| {
            let cwd = self.root.join(engine).join("cwd");
            let report = fs::read(cwd.join("out/result.json")).unwrap_or_default();
            let mut files = inventory(&cwd);
            files.retain(|name| name != "00000.log");
            (files, result_comparison_bytes(&report))
        };
        assert_eq!(observe("native"), observe("ares"), "{:?}", self.root);
        let native_cwd = self.root.join("native/cwd");
        let ares_cwd = self.root.join("ares/cwd");
        (native_cwd, ares_cwd)
    }
}

pub(super) fn joined(paths: &[PathBuf]) -> OsString {
    let mut value = OsString::new();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            value.push(";");
        }
        value.push(path);
    }
    value
}

pub(super) fn header_value(gcode: &[u8], key: &str) -> Option<String> {
    let prefix = format!("; {key} = ");
    String::from_utf8_lossy(gcode)
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
}

pub(super) fn compare_header(native: &[u8], ares: &[u8], key: &str, root: &Path) {
    let left = header_value(native, key);
    let right = header_value(ares, key);
    assert_eq!(right, left, "{key} differs; {root:?}");
}
