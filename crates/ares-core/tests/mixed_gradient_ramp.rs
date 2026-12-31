//! Reference values from the original `FilamentBitmapUtils.cpp:193-284`
//! (`mixed_gradient_ramp`, `sample_gradient_ramp`, `blend_n_colors`), built as
//! `tools/chain-probe/mixed-gradient-ramp.cpp` against the original
//! `OrcaSlicer/src/libslic3r/FilamentMixer.cpp`. Each case checks ten bands of the
//! original 64-band ramp at indexes 0, 1, 7, 15, 31, 32, 47, 55, 62 and 63.

use ares_core::mixed_gradient_ramp;

const STRAIGHT_PICKS: [&str; 10] = [
    "#2600F1", "#2800EC", "#3500CE", "#4600AA", "#6E0070", "#71006D", "#A00045", "#BD0036",
    "#D9002B", "#DD0029",
];
const RANGE_PICKS: [&str; 10] = [
    "#3600CA", "#3800C6", "#4200B2", "#50009A", "#6E006F", "#71006D", "#93004E", "#A70041",
    "#BA0037", "#BD0035",
];
const CUSTOM_PICKS: [&str; 10] = [
    "#2E00DD", "#3000D8", "#3D00BC", "#4F009A", "#7C0061", "#80005E", "#AE003D", "#C00034",
    "#CC002F", "#CE002F",
];
const INVALID_PICKS: [&str; 10] = [
    "#DEB8CA", "#DFB4C7", "#E79DB4", "#EF829D", "#F95372", "#FA5170", "#FD304C", "#FC223A",
    "#FA172B", "#FA1628",
];
const PICK_INDEXES: [usize; 10] = [0, 1, 7, 15, 31, 32, 47, 55, 62, 63];

fn colours(first: &str, second: &str) -> [String; 2] {
    [first.to_owned(), second.to_owned()]
}

fn assert_picks(actual: &[String], expected: &[&str; 10]) {
    assert_eq!(actual.len(), 64);
    for (index, value) in PICK_INDEXES.into_iter().zip(expected) {
        assert_eq!(&actual[index], value, "band {index}");
    }
}

#[test]
fn straight_line_matches_the_original_ramp() {
    let actual = mixed_gradient_ramp(true, &[1, 2], &colours("#FF0000", "#0000FF"), "", "");
    assert_picks(&actual, &STRAIGHT_PICKS);
}

#[test]
fn range_matches_the_original_ramp() {
    let actual = mixed_gradient_ramp(true, &[1, 2], &colours("#FF0000", "#0000FF"), "0.2,0.8", "");
    assert_picks(&actual, &RANGE_PICKS);
}

#[test]
fn custom_curve_wins_over_range_and_matches_the_original_ramp() {
    let actual = mixed_gradient_ramp(
        true,
        &[1, 2],
        &colours("#FF0000", "#0000FF"),
        "0.2,0.8",
        "0,0.15|0.25,0.35|0.75,0.75|1,0.85",
    );
    assert_picks(&actual, &CUSTOM_PICKS);
}

#[test]
fn invalid_component_colour_falls_back_to_the_original_grey() {
    let actual = mixed_gradient_ramp(true, &[1, 2], &colours("#FF0000", "not-a-colour"), "", "");
    assert_picks(&actual, &INVALID_PICKS);
}

#[test]
fn three_components_and_non_gradient_slots_have_no_ramp() {
    let colours = colours("#FF0000", "#0000FF");
    assert!(mixed_gradient_ramp(true, &[1, 2, 3], &colours, "", "").is_empty());
    assert!(mixed_gradient_ramp(false, &[1, 2], &colours, "", "").is_empty());
}
