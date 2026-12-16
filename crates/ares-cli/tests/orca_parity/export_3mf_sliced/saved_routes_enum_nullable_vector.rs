use std::fs;

use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_nozzle_type_matches_native() {
    let pair = run_saved_slice(&["--nozzle-type=brass"]);
    assert_saved_slice(&pair, "; nozzle_type = brass");
}

#[test]
fn saved_slice_detached_nozzle_type_matches_native() {
    let pair = run_saved_slice(&["--nozzle-type", "brass"]);
    assert_saved_slice(&pair, "; nozzle_type = brass");
}

#[test]
fn saved_slice_nozzle_type_with_nil_matches_native() {
    let pair = run_saved_slice(&["--nozzle-type=brass,nil"]);
    assert_saved_slice(&pair, "; nozzle_type = brass,nil");
}

#[test]
fn saved_slice_nozzle_type_repeated_appends_matches_native() {
    let pair = run_saved_slice(&["--nozzle-type=brass", "--nozzle-type=nil"]);
    assert_saved_slice(&pair, "; nozzle_type = brass,nil");
}

#[test]
fn saved_slice_nozzle_type_trailing_comma_matches_native() {
    let pair = run_saved_slice(&["--nozzle-type=brass,"]);
    assert_saved_slice(&pair, "; nozzle_type = brass");
}

#[test]
fn saved_slice_all_nil_nozzle_type_omits_footer_matches_native() {
    let pair = run_saved_slice(&["--nozzle-type=nil"]);
    assert_saved_slice(&pair, "; different_settings_to_system = ;;nozzle_type");
    let native = fs::read_to_string(pair.native.join("out/plate_1.gcode")).unwrap();
    assert!(
        !native
            .lines()
            .any(|line| line.starts_with("; nozzle_type = ")),
        "all-nil footer line present in Native G-code"
    );
}

#[test]
fn saved_slice_filament_z_hop_types_matches_native() {
    let pair = run_saved_slice(&["--filament-z-hop-types=Auto Lift"]);
    assert_saved_slice(&pair, "; filament_z_hop_types = Auto Lift");
}

#[test]
fn saved_slice_all_nil_filament_z_hop_types_matches_native() {
    let pair = run_saved_slice(&["--filament-z-hop-types=nil"]);
    assert_saved_slice(&pair, "; different_settings_to_system = ;;");
    let native = fs::read_to_string(pair.native.join("out/plate_1.gcode")).unwrap();
    assert!(
        !native
            .lines()
            .any(|line| line.starts_with("; filament_z_hop_types = ")),
        "all-nil footer line present in Native G-code"
    );
}

#[test]
fn saved_slice_filament_retract_lift_enforce_matches_native() {
    let pair = run_saved_slice(&[
        "--filament-retract-lift-enforce=Top Only",
        "--filament-retract-lift-above=0.3",
        "--retraction-minimum-travel=0",
    ]);
    assert_saved_slice(&pair, "; filament_retract_lift_enforce = Top Only");
}

#[test]
fn saved_slice_nozzle_type_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; nozzle_type = undefine");
}
