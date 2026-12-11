use std::fs;

use super::saved_routes::{assert_saved_slice, run_saved_slice};

#[test]
fn saved_slice_nullable_bool_vector_zero_matches_native() {
    let pair = run_saved_slice(&["--enable-overhang-speed=0"]);
    assert_saved_slice(&pair, "; enable_overhang_speed = 0");
}

#[test]
fn saved_slice_nullable_bool_vector_true_matches_native() {
    let pair = run_saved_slice(&["--enable-overhang-speed=true"]);
    assert_saved_slice(&pair, "; enable_overhang_speed = 1");
}

#[test]
fn saved_slice_nullable_bool_vector_with_nil_matches_native() {
    let pair = run_saved_slice(&["--enable-overhang-speed=1,nil"]);
    assert_saved_slice(&pair, "; enable_overhang_speed = 1,nil");
}

#[test]
fn saved_slice_nullable_bool_vector_repeated_appends_matches_native() {
    let pair = run_saved_slice(&["--enable-overhang-speed=0", "--enable-overhang-speed=1"]);
    assert_saved_slice(&pair, "; enable_overhang_speed = 0,1");
}

#[test]
fn saved_slice_all_nil_nullable_bool_vector_omits_footer_matches_native() {
    let pair = run_saved_slice(&["--enable-overhang-speed=nil"]);
    assert_saved_slice(
        &pair,
        "; different_settings_to_system = enable_overhang_speed;;",
    );
    let native = fs::read_to_string(pair.native.join("out/plate_1.gcode")).unwrap();
    assert!(
        !native
            .lines()
            .any(|line| line.starts_with("; enable_overhang_speed = ")),
        "all-nil footer line present in Native G-code"
    );
}

#[test]
fn saved_slice_filament_nullable_bool_vector_matches_native() {
    let pair = run_saved_slice(&["--filament-wipe=1"]);
    assert_saved_slice(&pair, "; filament_wipe = 1");
}

#[test]
fn saved_slice_filament_nullable_bool_vector_true_matches_native() {
    let pair = run_saved_slice(&["--filament-wipe=true"]);
    assert_saved_slice(&pair, "; filament_wipe = 1");
}

#[test]
fn saved_slice_filament_nullable_bool_vector_with_nil_matches_native() {
    let pair = run_saved_slice(&["--filament-wipe=1,nil"]);
    assert_saved_slice(&pair, "; filament_wipe = 1,nil");
}

#[test]
fn saved_slice_filament_nullable_bool_vector_repeated_appends_matches_native() {
    let pair = run_saved_slice(&["--filament-wipe=1", "--filament-wipe=nil"]);
    assert_saved_slice(&pair, "; filament_wipe = 1,nil");
}

#[test]
fn saved_slice_nullable_bool_vector_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; enable_overhang_speed = 1");
}

#[test]
fn saved_slice_bare_filament_nullable_bool_vector_matches_native() {
    let pair = run_saved_slice(&["--filament-wipe"]);
    assert_saved_slice(&pair, "; filament_wipe = 1");
}

#[test]
fn saved_slice_bare_enable_overhang_speed_vector_matches_native() {
    let pair = run_saved_slice(&["--enable-overhang-speed"]);
    assert_saved_slice(&pair, "; enable_overhang_speed = 1");
}

#[test]
fn saved_slice_bare_then_nil_filament_nullable_bool_vector_matches_native() {
    let pair = run_saved_slice(&["--filament-wipe", "--filament-wipe=nil"]);
    assert_saved_slice(&pair, "; filament_wipe = 1,nil");
}
