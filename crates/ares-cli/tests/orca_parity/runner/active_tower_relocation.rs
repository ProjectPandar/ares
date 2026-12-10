//! Saved two-plate active Type1 tower footprint parity.
//!
//! The equal-bed arrange-on case compares the first active tower-body section through the
//! public saved-project CLI path in the official and seeded lanes.

use crate::runner::{OrcaRunner, native_api_cli::NativeCase, repo_root};
use std::fs;

const PROJECT: &str = "tests/parity/validation/print-bed-two-plates.3mf";

fn first_tower_segment(gcode: &str) -> Vec<&str> {
    let mut lines = gcode.lines();
    while let Some(line) = lines.next() {
        if line == "; WIPE_TOWER_START" {
            return lines.by_ref().take(4).collect();
        }
    }
    panic!("G-code has no active prime-tower section");
}

fn slice_with_arrange(label: &str, arrange: &str) -> (NativeCase, String) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = fs::read(repo_root().join(PROJECT)).unwrap();
    let machine =
        repo_root().join("OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab X2D 0.4 nozzle.json");
    let machine = machine.to_string_lossy().into_owned();
    let native = NativeCase::slice_live_with_args(
        &runner,
        &project,
        &format!("active-tower-relocation-{label}"),
        &[
            "--uptodate",
            "--uptodate-settings",
            &machine,
            "--arrange",
            arrange,
        ],
    );
    let output = native.root.join("ares");
    fs::create_dir_all(&output).unwrap();
    let command = crate::runner::application::CliCommand::new(env!("CARGO_BIN_EXE_ares"))
        .args([
            "--uptodate",
            "--uptodate-settings",
            &machine,
            "--arrange",
            arrange,
        ])
        .args(["--slice", "0", "--outputdir"])
        .arg(&output)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(
        command.status.success(),
        "{label}: Ares stderr\n{}",
        String::from_utf8_lossy(&command.stderr)
    );
    let ares = fs::read_to_string(output.join("plate_1.gcode")).unwrap();
    (native, ares)
}

#[test]
fn equal_bed_two_plate_arrange_on_matches_native_tower_footprint() {
    let (native, ares) = slice_with_arrange("arrange-on", "1");
    assert_eq!(
        first_tower_segment(&ares),
        first_tower_segment(&native.native),
        "arrange-on active prime-tower body"
    );
}
