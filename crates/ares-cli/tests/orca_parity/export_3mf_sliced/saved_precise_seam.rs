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
