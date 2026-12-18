//! Slicedata cache export parity cases.
#![cfg(target_os = "linux")]

use crate::runner::OrcaRunner;

use super::cli_top_level_slice_actions::{Case, MK4, X1C, compare_case, compare_direct_case};

const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

#[test]
fn slicedata_export_bytes_match_native_on_default_profiles() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (profile, fixture) in [("mk4", MK4), ("x1c", X1C)] {
        for (mode, debug) in [("compact", "0"), ("tab", "4")] {
            let name = format!("export-slicedata-{profile}-{mode}");
            compare_case(
                &runner,
                &Case {
                    name: &name,
                    fixture,
                    args: &[
                        "--debug",
                        debug,
                        "--export-slicedata",
                        "out/cache",
                        "--slice",
                        "1",
                        "--outputdir",
                        "out",
                        "saved.3mf",
                    ],
                    ares_prefix: &[],
                    exit: 0,
                    stderr: false,
                    prepare: &["out/cache"],
                },
            );
        }
    }
}

#[test]
fn slicedata_export_all_plates_stops_at_failing_plate_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_direct_case(
        &runner,
        &Case {
            name: "export-slicedata-all-plates-missing-root",
            fixture: TWO_PLATES,
            args: &[
                "--debug",
                "0",
                "--export-slicedata",
                "out/cache",
                "--slice",
                "0",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 203,
            stderr: true,
            prepare: &["out"],
        },
    );
}
