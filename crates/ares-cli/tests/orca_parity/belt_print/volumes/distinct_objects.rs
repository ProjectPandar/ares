use super::{placement, stock_multipart_slots::uses_only_slot};

#[test]
fn prints_two_single_part_objects_using_only_the_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-two-slots.3mf"
    ));
}

#[test]
fn prints_a_multipart_object_beside_a_single_part_using_only_the_first_slot() {
    compare(include_bytes!(
        "../../../../../../tests/parity/belt-placement/ir3-v2-distinct-objects-multipart-two-slots.3mf"
    ));
}

fn compare(project: &[u8]) {
    placement::compare(project, "belt-distinct-", |native| {
        uses_only_slot(native, 0, 2)
    });
}
