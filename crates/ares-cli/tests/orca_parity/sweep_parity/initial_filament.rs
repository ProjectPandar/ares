//! Prints whose initial filament differs from slot 0 or from the first
//! non-support filament (`GCode.cpp:3759-3780,4418,11408-11420`).

use std::ffi::OsString;

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn compare(label: &str, project: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(label);
    let mut argv = ["--debug", "0", "--slice", "0", "--outputdir", "out"]
        .iter()
        .chain(options)
        .map(OsString::from)
        .collect::<Vec<_>>();
    argv.push(
        repo_root()
            .join("tests/parity/filament-group-flush-mechanisms")
            .join(project)
            .into_os_string(),
    );
    compare_slice(&runner, &root, &argv);
}

/// The scalar retraction names hold the values of the initial filament until
/// the first `set_extruder` completes (`GCode.cpp:3773-3780,4418,11416-11420`).
#[test]
fn initial_change_uses_the_initial_filament_retraction() {
    compare(
        "sweep-initial-change-names-",
        "x2d_pla_three_filaments_outside_absolute_gap.3mf",
        &["--filament-is-support=1,0,0"],
    );
}

#[test]
fn start_code_uses_the_initial_filament() {
    let names = "; {current_extruder} {current_hotend} {retraction_distance_when_ec} \
        {long_retraction_when_ec} {retraction_distance_when_cut} {long_retraction_when_cut}";
    compare(
        "sweep-start-code-names-",
        "x2d_pla_three_filaments_outside_absolute_gap.3mf",
        &[
            "--first-layer-print-sequence=2,1,3",
            &format!("--file-start-gcode={names}"),
            &format!("--machine-start-gcode={names}"),
        ],
    );
}
