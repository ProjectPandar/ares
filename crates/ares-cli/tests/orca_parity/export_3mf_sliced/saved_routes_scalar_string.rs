use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_scalar_string_matches_native() {
    let pair = run_saved_slice(&["--notes", "w3 probe"]);
    assert_saved_slice(&pair, "; notes = w3 probe");
}

#[test]
fn saved_slice_scalar_string_attached_matches_native() {
    let pair = run_saved_slice(&["--notes=w3 probe"]);
    assert_saved_slice(&pair, "; notes = w3 probe");
}

#[test]
fn saved_slice_scalar_string_comma_matches_native() {
    let pair = run_saved_slice(&["--notes", "a,b;c=d"]);
    assert_saved_slice(&pair, "; notes = a,b;c=d");
}

#[test]
fn saved_slice_scalar_string_repeated_last_wins_matches_native() {
    let pair = run_saved_slice(&["--notes", "first", "--notes", "w3 probe"]);
    assert_saved_slice(&pair, "; notes = w3 probe");
}

#[test]
fn saved_slice_scalar_string_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; notes = ");
}
