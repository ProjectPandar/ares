use super::direct_stl_print_vectors::{compare, rejects};
use crate::runner::{OrcaRunner, repo_root};
use std::ffi::OsString;
use std::path::Path;

const OVERHANG_DIRTY: &str = ";overhang_fan_threshold;overhang_fan_threshold;";
const Z_HOP_DIRTY: &str = ";;;z_hop_types";
const LIFT_DIRTY: &str = ";;;retract_lift_enforce";
const EXTRUDER_TYPE_DIRTY: &str = ";;;extruder_type";
const DEFAULT_VOLUME_DIRTY: &str = ";;;default_nozzle_volume_type";
const VOLUME_DIRTY: &str = ";;;";

#[test]
fn attached_overhang_fan_threshold_matches_native() {
    compare(
        &["--slice", "0", "--overhang-fan-threshold=10%"],
        "overhang_fan_threshold",
        "10%",
        OVERHANG_DIRTY,
        &[],
    );
}

#[test]
fn detached_overhang_fan_threshold_matches_native() {
    compare(
        &["--overhang-fan-threshold", "10%", "--slice", "0"],
        "overhang_fan_threshold",
        "10%",
        OVERHANG_DIRTY,
        &[],
    );
}

#[test]
fn attached_extruder_type_matches_native() {
    compare(
        &["--slice", "0", "--extruder-type=Bowden"],
        "extruder_type",
        "Bowden",
        EXTRUDER_TYPE_DIRTY,
        &[],
    );
}

#[test]
fn attached_default_nozzle_volume_type_matches_native() {
    compare(
        &["--slice", "0", "--default-nozzle-volume-type=High Flow"],
        "default_nozzle_volume_type",
        "High Flow",
        DEFAULT_VOLUME_DIRTY,
        &[],
    );
}

#[test]
fn attached_z_hop_types_matches_native() {
    compare(
        &["--slice", "0", "--z-hop-types=Auto Lift"],
        "z_hop_types",
        "Auto Lift",
        Z_HOP_DIRTY,
        &[],
    );
}

#[test]
fn attached_z_hop_types_list_matches_native() {
    compare(
        &["--z-hop-types=Auto Lift,Normal Lift", "--slice", "0"],
        "z_hop_types",
        "Auto Lift,Normal Lift",
        Z_HOP_DIRTY,
        &[],
    );
}

#[test]
fn repeated_z_hop_types_appends_matches_native() {
    compare(
        &[
            "--z-hop-types=Auto Lift",
            "--slice",
            "0",
            "--z-hop-types=Normal Lift",
        ],
        "z_hop_types",
        "Auto Lift,Normal Lift",
        Z_HOP_DIRTY,
        &[],
    );
}

#[test]
fn trailing_comma_z_hop_types_matches_native() {
    compare(
        &["--z-hop-types=Auto Lift,", "--slice", "0"],
        "z_hop_types",
        "Auto Lift",
        Z_HOP_DIRTY,
        &[],
    );
}

#[test]
fn attached_retract_lift_enforce_matches_native() {
    compare(
        &["--slice", "0", "--retract-lift-enforce=Top Only"],
        "retract_lift_enforce",
        "Top Only",
        LIFT_DIRTY,
        &[],
    );
}

#[test]
fn attached_extruder_nozzle_volume_type_matches_native() {
    compare(
        &["--slice", "0", "--extruder-nozzle-volume-type=Hybrid"],
        "extruder_nozzle_volume_type",
        "Hybrid",
        VOLUME_DIRTY,
        &[],
    );
}

#[test]
fn overhang_fan_threshold_omission_preserves_loaded_preset() {
    compare(
        &["--slice", "0"],
        "overhang_fan_threshold",
        "25%,25%",
        ";;;",
        &[],
    );
}

#[test]
fn unknown_z_hop_type_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--z-hop-types=bogus", "missing.stl"],
        None,
    );
}

#[test]
fn nil_overhang_fan_threshold_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--overhang-fan-threshold=nil",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn interior_empty_z_hop_types_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--z-hop-types=Auto Lift,,Normal Lift",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn loaded_vivedino_default_nozzle_volume_type_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Vivedino/machine/Xplorer Single 0.4 nozzle.json");
    let process = profiles.join("Vivedino/process/0.20mm Standard @Xplorer 0.4.json");
    let filament =
        repo_root().join("tests/parity/validation/cli-exit/compat17/filament-generic-pla.json");
    let input = repo_root().join("tests/parity/stl-exact-repeated-corners/clean.stl");
    let settings = format!("{};{}", machine.display(), process.display());
    let argv: Vec<OsString> = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.to_str().unwrap(),
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let (native_report, native_gcode) = super::slice(runner.bin(), &root, "native", &argv);
    let (ares_report, ares_gcode) =
        super::slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares_report, native_report, "whole report at {root:?}");
    assert!(ares_gcode == native_gcode, "whole G-code at {root:?}");
    let text = std::str::from_utf8(&native_gcode).unwrap();
    assert!(
        text.lines()
            .any(|line| line == "; nozzle_volume_type = High Flow"),
        "loaded printer default volume type at {root:?}"
    );
}
