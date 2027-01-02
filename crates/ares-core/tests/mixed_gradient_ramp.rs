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

/// The 20 pixel rows of the 2.5.5 Mixed Filament row swatch for `alternating.3mf` with
/// `filament_mixed_gradient` on, top to bottom. Row `i` sits at `1 - (i + 0.5) / 20` of the height.
const WINDOW_SWATCH_ROWS: [&str; 20] = [
    "#D78641", "#CE8B3D", "#C59139", "#BC9636", "#B39C33", "#AAA12F", "#A1A72C", "#97AD29",
    "#8EB226", "#84B823", "#7BBE20", "#71C41E", "#67CA1B", "#5DD018", "#53D615", "#49DC13",
    "#3FE210", "#34E80D", "#2AEE0A", "#1FF408",
];

fn rgb(hex: &str) -> [u8; 3] {
    std::array::from_fn(|channel| {
        u8::from_str_radix(&hex[1 + channel * 2..3 + channel * 2], 16).unwrap()
    })
}

#[test]
fn sixty_four_bands_match_the_2_5_5_window_swatch_at_the_same_height() {
    let ramp = mixed_gradient_ramp(true, &[1, 2], &colours("#F2754E", "#00FF00"), "", "");
    assert_eq!(ramp.len(), 64);
    for (row, expected) in WINDOW_SWATCH_ROWS.into_iter().enumerate() {
        let position = 1.0 - (row as f64 + 0.5) / 20.0;
        let index = ((position * ramp.len() as f64) as usize).min(ramp.len() - 1);
        let actual = rgb(&ramp[index]);
        let expected = rgb(expected);
        for channel in 0..3 {
            let difference = actual[channel].abs_diff(expected[channel]);
            assert!(
                difference <= 3,
                "row {row} band {index} ({actual:?} vs {expected:?}): channel {channel} differs by {difference}"
            );
        }
    }
}

fn session_filament_slots(range: &str) -> ares_core::FilamentSlots {
    use serde_json::json;
    use std::io::{Cursor, Read, Write};

    let source = include_bytes!("../../../tests/parity/mixed-filament-runtime/alternating.3mf");
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let mut config: serde_json::Value = serde_json::from_str(&text).unwrap();
            config["filament_mixed_gradient"] = json!(["0", "0", "1"]);
            config["filament_mixed_gradient_range"] = json!(["", "", range]);
            writer
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            writer
                .write_all(serde_json::to_string(&config).unwrap().as_bytes())
                .unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    let bytes = writer.finish().unwrap().into_inner();
    ares_core::PlaterSession::load(bytes)
        .unwrap()
        .filament_slots()
}

#[test]
fn mixed_gradient_slot_view_orders_components_by_range_direction() {
    assert!(!session_filament_slots("").slots[2].mixed_gradient_reversed);
    assert!(!session_filament_slots("0.8,0.2").slots[2].mixed_gradient_reversed);
    assert!(session_filament_slots("0.2,0.8").slots[2].mixed_gradient_reversed);
}
