use super::resaved;

const HEAD_MAP: &str = "imex-plate-routing/head-filament-map.3mf";
const MIRROR: &str = "imex-plate-routing/idex-mirror-firmware.3mf";
const CUSTOM: &str = "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf";
const ZERO: &str =
    "filament-group-flush-mechanisms/x2d_pla_short_objects_descending_prior_state.3mf";
const ABSENT: &str = "adaptive-cubic-bodies/k1-adaptive.3mf";
const SLICE: &[&str] = &["--slice", "1"];

// Shared meshes can change the object IDs in model_instance independently of the plate config.
fn plate_metadata(bytes: &[u8]) -> Vec<&str> {
    std::str::from_utf8(bytes)
        .unwrap()
        .split("<plate>")
        .skip(1)
        .map(|block| {
            let (plate, _) = block.split_once("</plate>").unwrap();
            plate.split("<model_instance>").next().unwrap()
        })
        .collect()
}

fn compare(fixture: &str, options: &[&str]) {
    resaved::compare_member(
        fixture,
        options,
        "Metadata/model_settings.config",
        |native, ares| {
            let expected = plate_metadata(native);
            assert!(!expected.is_empty());
            assert_eq!(
                expected,
                plate_metadata(ares),
                "plate options for {fixture}"
            );
        },
    );
}

#[test]
fn saved_copy_keeps_head_map() {
    compare(HEAD_MAP, &[]);
}

#[test]
fn sliced_copy_keeps_head_map() {
    compare(HEAD_MAP, SLICE);
}

#[test]
fn saved_mirror_keeps_mode_without_head_map() {
    compare(MIRROR, &[]);
}

#[test]
fn sliced_mirror_keeps_mode_without_head_map() {
    compare(MIRROR, SLICE);
}

#[test]
fn saved_plate_keeps_custom_layer_sequences() {
    compare(CUSTOM, &[]);
}

#[test]
fn sliced_plate_keeps_custom_layer_sequences() {
    compare(CUSTOM, SLICE);
}

#[test]
fn saved_plate_keeps_explicit_zero_sequence_count() {
    compare(ZERO, &[]);
}

#[test]
fn sliced_plate_keeps_explicit_zero_sequence_count() {
    compare(ZERO, SLICE);
}

#[test]
fn saved_plate_leaves_absent_options_out() {
    compare(ABSENT, &[]);
}

#[test]
fn sliced_plate_leaves_absent_options_out() {
    compare(ABSENT, SLICE);
}
