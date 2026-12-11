use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_strings_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; filament_type = PLA");
}

#[test]
fn saved_slice_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG"]);
    assert_saved_slice(&pair, "; filament_type = PETG");
}

#[test]
fn saved_slice_semicolon_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG;ABS"]);
    assert_saved_slice(&pair, "; filament_type = PETG;ABS");
}

#[test]
fn saved_slice_quoted_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=\"PETG;ABS\""]);
    assert_saved_slice(&pair, "; filament_type = \"PETG;ABS\"");
}

#[test]
fn saved_slice_tab_escape_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=\"a\\tb\""]);
    assert_saved_slice(&pair, "; filament_type = atb");
}

#[test]
fn saved_slice_comma_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG,ABS"]);
    assert_saved_slice(&pair, "; filament_type = PETG,ABS");
}

#[test]
fn saved_slice_detached_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type", "PETG"]);
    assert_saved_slice(&pair, "; filament_type = PETG");
}

#[test]
fn saved_slice_repeated_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG", "--filament-type=ABS"]);
    assert_saved_slice(&pair, "; filament_type = PETG;ABS");
}

#[test]
fn saved_slice_filament_notes_matches_native() {
    let pair = run_saved_slice(&["--filament-notes=hello"]);
    assert_saved_slice(&pair, "; filament_notes = hello");
}
