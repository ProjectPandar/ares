use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_scalar_point_matches_native() {
    let pair = run_saved_slice(&["--best-object-pos", "0.6x0.4"]);
    assert_saved_slice(&pair, "; best_object_pos = 0.6,0.4");
}

#[test]
fn saved_slice_scalar_point_attached_matches_native() {
    let pair = run_saved_slice(&["--best-object-pos=0.6x0.4"]);
    assert_saved_slice(&pair, "; best_object_pos = 0.6,0.4");
}

#[test]
fn saved_slice_scalar_point_comma_matches_native() {
    let pair = run_saved_slice(&["--best-object-pos", "0.6,0.4"]);
    assert_saved_slice(&pair, "; best_object_pos = 0.6,0.4");
}

#[test]
fn saved_slice_scalar_point_repeated_last_wins_matches_native() {
    let pair = run_saved_slice(&[
        "--best-object-pos",
        "0.1x0.1",
        "--best-object-pos",
        "0.6x0.4",
    ]);
    assert_saved_slice(&pair, "; best_object_pos = 0.6,0.4");
}

#[test]
fn saved_slice_scalar_point_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; best_object_pos = 0.5,0.5");
}

#[test]
fn saved_slice_scalar_bed_mesh_point_matches_native() {
    let pair = run_saved_slice(&["--bed-mesh-probe-distance", "60x60"]);
    assert_saved_slice(&pair, "; bed_mesh_probe_distance = 60,60");
}

#[test]
fn saved_slice_scalar_bed_mesh_point_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; bed_mesh_probe_distance = 50,50");
}
