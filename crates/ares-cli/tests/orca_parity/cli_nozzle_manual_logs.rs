#![cfg(target_os = "linux")]
//! Nozzle Manual grouping failure diagnostics (TODO 784 group 2).

use super::cli_random_differences::harness::{Case, compare};

#[test]
fn nozzle_manual_missing_group_logs_match_native() {
    let _ = compare(Case {
        label: "nozzle-manual-missing-group-logs",
        fixture: "cli-explicit-machine-limits/cube10.stl",
        args: &[
            "--slice",
            "0",
            "--outputdir",
            "out",
            "--load-settings",
            "presets/machine.json;presets/process.json",
            "--load-filaments",
            "presets/filament.json",
            "--filament-map-mode",
            "Nozzle Manual",
        ],
        input: true,
    });
}
