use super::{
    super::{compare_project, compare_project_with_native},
    stock_multipart_slots::uses_only_slot,
};

#[test]
fn prints_two_part_copies_across_the_belt_with_one_slot() {
    compare_project(
        "ir3-v2-two-part-copies-lateral-one-slot",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-one-slot.3mf"
        )
        .to_vec(),
    );
}

#[test]
fn prints_two_part_copies_across_the_belt_using_only_slot_two() {
    compare_project_with_native(
        "ir3-v2-two-part-copies-lateral-two-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-two-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_two_part_copies_along_the_belt_with_one_slot() {
    compare_project(
        "ir3-v2-two-part-copies-along-belt-one-slot",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-along-belt-one-slot.3mf"
        )
        .to_vec(),
    );
}

#[test]
fn prints_two_part_copies_along_the_belt_using_only_slot_two() {
    compare_project_with_native(
        "ir3-v2-two-part-copies-along-belt-two-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-two-part-copies-along-belt-two-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_three_part_copies_across_the_belt_with_one_slot() {
    compare_project(
        "ir3-v2-three-part-copies-lateral-one-slot",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-lateral-one-slot.3mf"
        )
        .to_vec(),
    );
}

#[test]
fn prints_three_part_copies_across_the_belt_using_only_slot_two() {
    compare_project_with_native(
        "ir3-v2-three-part-copies-lateral-two-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-lateral-two-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_three_part_copies_along_the_belt_with_one_slot() {
    compare_project(
        "ir3-v2-three-part-copies-along-belt-one-slot",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-along-belt-one-slot.3mf"
        )
        .to_vec(),
    );
}

#[test]
fn prints_three_part_copies_along_the_belt_using_only_slot_two() {
    compare_project_with_native(
        "ir3-v2-three-part-copies-along-belt-two-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-along-belt-two-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}
