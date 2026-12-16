use super::{
    comparator::{self, compare_members},
    resaved, tower_bbox,
};

const PAINTED_BLOCKED: &str = "saved-precise-seam-volumes/painted-blocked.3mf";
const PLATE: &str = "Metadata/plate_1.json";

fn take_plate(members: &mut Vec<comparator::Member>) -> Vec<u8> {
    let count = members.iter().filter(|entry| entry.name == PLATE).count();
    assert_eq!(count, 1, "{PLATE} count");
    let index = members
        .iter()
        .position(|entry| entry.name == PLATE)
        .unwrap();
    members.remove(index).bytes
}

/// A saved BBL project with a precise-seam modifier volume
/// (`bbs_3mf.cpp:8343-8347,8395-8400`) slices on the CLI route and keeps the
/// typed helper in the exported archive. The wipe-tower
/// `Metadata/plate_1.json` fields follow the existing tower-bounds comparison
/// (`ard-sliced-wipe-tower-bbox.md`); every other member compares byte-exact.
#[test]
fn cli_saved_sliced_3mf_with_precise_seam_modifier_matches_native_archive() {
    resaved::compare_archives(
        PAINTED_BLOCKED,
        &["--slice", "1"],
        |mut native, mut ares| {
            let native_plate = take_plate(&mut native);
            let ares_plate = take_plate(&mut ares);
            tower_bbox::compare_tower_member(&native_plate, &ares_plate, PAINTED_BLOCKED);
            compare_members(native, ares);
        },
    );
}

fn compare_creality(fixture: &str) {
    let path = format!("saved-precise-seam-volumes/{fixture}.3mf");
    resaved::compare_archives(&path, &["--slice", "1"], compare_members);
}

/// The 11 Creality Ender-3 precise-seam fixtures and the `invalid`/`onnormal`
/// controls use profiles without a prime tower, so the complete exported
/// archive compares member-by-member after banner and checksum normalization.
#[test]
fn cli_saved_sliced_creality_blocked_precise_seam_matches_native() {
    compare_creality("blocked");
}

#[test]
fn cli_saved_sliced_creality_blocked_nearest_precise_seam_matches_native() {
    compare_creality("blocked-nearest");
}

#[test]
fn cli_saved_sliced_creality_center_precise_seam_matches_native() {
    compare_creality("center");
}

#[test]
fn cli_saved_sliced_creality_dormant_precise_seam_matches_native() {
    compare_creality("dormant");
}

#[test]
fn cli_saved_sliced_creality_enforced_precise_seam_matches_native() {
    compare_creality("enforced");
}

#[test]
fn cli_saved_sliced_creality_enforced_nearest_precise_seam_matches_native() {
    compare_creality("enforced-nearest");
}

#[test]
fn cli_saved_sliced_creality_mixed_precise_seam_matches_native() {
    compare_creality("mixed");
}

#[test]
fn cli_saved_sliced_creality_mixed_nearest_precise_seam_matches_native() {
    compare_creality("mixed-nearest");
}

#[test]
fn cli_saved_sliced_creality_neutral_precise_seam_matches_native() {
    compare_creality("neutral");
}

#[test]
fn cli_saved_sliced_creality_neutral_nearest_precise_seam_matches_native() {
    compare_creality("neutral-nearest");
}

#[test]
fn cli_saved_sliced_creality_right_precise_seam_matches_native() {
    compare_creality("right");
}

#[test]
fn cli_saved_sliced_creality_invalid_seam_control_matches_native() {
    compare_creality("invalid");
}

#[test]
fn cli_saved_sliced_creality_onnormal_seam_control_matches_native() {
    compare_creality("onnormal");
}
