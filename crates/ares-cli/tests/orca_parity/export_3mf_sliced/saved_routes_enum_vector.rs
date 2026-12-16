use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_overhang_fan_threshold_matches_native() {
    let pair = run_saved_slice(&["--overhang-fan-threshold=10%"]);
    assert_saved_slice(&pair, "; overhang_fan_threshold = 10%");
}

#[test]
fn saved_slice_overhang_fan_threshold_list_matches_native() {
    let pair = run_saved_slice(&["--overhang-fan-threshold=10%,95%"]);
    assert_saved_slice(&pair, "; overhang_fan_threshold = 10%,95%");
}

#[test]
fn saved_slice_detached_overhang_fan_threshold_matches_native() {
    let pair = run_saved_slice(&["--overhang-fan-threshold", "10%"]);
    assert_saved_slice(&pair, "; overhang_fan_threshold = 10%");
}

#[test]
fn saved_slice_extruder_type_matches_native() {
    let pair = run_saved_slice(&["--extruder-type=Bowden"]);
    assert_saved_slice(&pair, "; extruder_type = Bowden");
}

#[test]
fn saved_slice_default_nozzle_volume_type_matches_native() {
    let pair = run_saved_slice(&["--default-nozzle-volume-type=High Flow"]);
    assert_saved_slice(&pair, "; default_nozzle_volume_type = High Flow");
}

#[test]
fn saved_slice_z_hop_types_matches_native() {
    let pair = run_saved_slice(&["--z-hop-types=Auto Lift"]);
    assert_saved_slice(&pair, "; z_hop_types = Auto Lift");
}

#[test]
fn saved_slice_z_hop_types_list_matches_native() {
    let pair = run_saved_slice(&["--z-hop-types=Auto Lift,Normal Lift"]);
    assert_saved_slice(&pair, "; z_hop_types = Auto Lift,Normal Lift");
}

#[test]
fn saved_slice_z_hop_types_repeated_appends_matches_native() {
    let pair = run_saved_slice(&["--z-hop-types=Auto Lift", "--z-hop-types=Normal Lift"]);
    assert_saved_slice(&pair, "; z_hop_types = Auto Lift,Normal Lift");
}

#[test]
fn saved_slice_detached_z_hop_types_matches_native() {
    let pair = run_saved_slice(&["--z-hop-types", "Auto Lift"]);
    assert_saved_slice(&pair, "; z_hop_types = Auto Lift");
}

#[test]
fn saved_slice_z_hop_types_trailing_comma_matches_native() {
    let pair = run_saved_slice(&["--z-hop-types=Auto Lift,"]);
    assert_saved_slice(&pair, "; z_hop_types = Auto Lift");
}

#[test]
fn saved_slice_retract_lift_enforce_matches_native() {
    let pair = run_saved_slice(&[
        "--retract-lift-enforce=Top Only",
        "--retract-lift-above=0.3",
        "--retraction-minimum-travel=0",
    ]);
    assert_saved_slice(&pair, "; retract_lift_enforce = Top Only");
}

#[test]
fn saved_slice_extruder_nozzle_volume_type_matches_native() {
    let pair = run_saved_slice(&["--extruder-nozzle-volume-type=Hybrid"]);
    assert_saved_slice(&pair, "; extruder_nozzle_volume_type = Hybrid");
}

#[test]
fn saved_slice_overhang_fan_threshold_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; overhang_fan_threshold = 50%");
}
