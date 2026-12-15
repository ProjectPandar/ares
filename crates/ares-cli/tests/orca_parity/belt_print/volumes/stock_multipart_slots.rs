use super::super::{compare_project, compare_project_with_native};
use super::{Volume, with_volumes};

#[cfg(target_os = "linux")]
#[path = "stock_multipart_slots/cutters.rs"]
mod cutters;
#[cfg(target_os = "linux")]
#[path = "stock_multipart_slots/filaments.rs"]
mod filaments;

const SINGLE_PART_TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
);
const MULTIPART_ONE_SLOT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-multipart-one-slot.3mf");
const MULTIPART_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf");
const SINGLE_PART_SLOT_2: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots-slot2.3mf"
);
const MULTIPART_SLOT_2: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots-slot2.3mf"
);
const SINGLE_PART_THREE_SLOTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-three-slots.3mf"
);
const MULTIPART_THREE_SLOTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-slots.3mf"
);

#[test]
fn prints_single_part_with_an_unused_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-two-slots",
        SINGLE_PART_TWO_SLOTS.to_vec(),
        |native| uses_only_slot(native, 0, 2),
    );
}

#[test]
fn prints_single_part_using_only_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-two-slots-slot2",
        SINGLE_PART_SLOT_2.to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_single_part_with_two_unused_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-three-slots",
        SINGLE_PART_THREE_SLOTS.to_vec(),
        |native| uses_only_slot(native, 0, 3),
    );
}

#[test]
fn prints_multipart_with_one_slot_on_stock_ir3_v2() {
    compare_project(
        "stock-ir3-v2-multipart-one-slot",
        MULTIPART_ONE_SLOT.to_vec(),
    );
}

#[test]
fn prints_multipart_with_an_unused_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-two-slots",
        MULTIPART_TWO_SLOTS.to_vec(),
        |native| uses_only_slot(native, 0, 2),
    );
}

#[test]
fn prints_multipart_using_only_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-two-slots-slot2",
        MULTIPART_SLOT_2.to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_multipart_with_two_unused_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-three-slots",
        MULTIPART_THREE_SLOTS.to_vec(),
        |native| uses_only_slot(native, 0, 3),
    );
}

#[test]
fn prints_single_part_using_second_of_three_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-three-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-three-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 3),
    );
}

#[test]
fn prints_single_part_using_third_of_three_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-three-slots-slot3",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-three-slots-slot3.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 2, 3),
    );
}

#[test]
fn prints_multipart_using_second_of_three_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-three-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 3),
    );
}

#[test]
fn prints_multipart_using_third_of_three_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-three-slots-slot3",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-slots-slot3.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 2, 3),
    );
}

#[test]
fn prints_single_part_using_first_of_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-four-slots-slot1",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot1.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 0, 4),
    );
}

#[test]
fn prints_single_part_using_fourth_of_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-four-slots-slot4",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot4.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 3, 4),
    );
}

#[test]
fn prints_multipart_using_first_of_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-four-slots-slot1",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-four-slots-slot1.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 0, 4),
    );
}

#[test]
fn prints_multipart_using_second_of_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-four-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-four-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 4),
    );
}

#[test]
fn prints_multipart_using_third_of_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-four-slots-slot3",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-four-slots-slot3.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 2, 4),
    );
}

#[test]
fn prints_multipart_using_fourth_of_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-four-slots-slot4",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-four-slots-slot4.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 3, 4),
    );
}

#[test]
fn prints_multipart_using_fifth_of_five_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-five-slots-slot5",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-five-slots-slot5.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 4, 5),
    );
}

#[test]
fn prints_multipart_using_first_of_sixty_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-64-slots-slot1",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-64-slots-slot1.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 0, 64),
    );
}

#[test]
fn prints_multipart_using_last_of_sixty_four_slots_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-64-slots-slot64",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-64-slots-slot64.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 63, 64),
    );
}

#[test]
fn prints_three_model_parts_with_one_slot_on_stock_ir3_v2() {
    compare_project(
        "stock-ir3-v2-multipart-three-parts-one-slot",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf"
        )
        .to_vec(),
    );
}

#[test]
fn prints_four_model_parts_with_one_slot_on_stock_ir3_v2() {
    compare_project(
        "stock-ir3-v2-multipart-four-parts-one-slot",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-four-parts-one-slot.3mf"
        )
        .to_vec(),
    );
}

#[test]
fn prints_three_model_parts_using_only_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-three-parts-two-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-three-parts-two-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_four_model_parts_using_only_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-four-parts-two-slots-slot2",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-multipart-four-parts-two-slots-slot2.3mf"
        )
        .to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn cuts_negative_volume_with_spare_slot_on_stock_ir3_v2() {
    super::super::compare_project_with_native(
        "stock-ir3-v2-negative-volume-two-slots",
        with_slots(super::STOCK_IR3_NEGATIVE, 2),
        |native| {
            uses_only_slot(native, 0, 2);
            assert!(
                native
                    .lines()
                    .any(|line| line == "; total layer number: 41")
            );
        },
    );
}

#[test]
fn cuts_negative_volume_on_both_copies_with_spare_slot() {
    let cutter = Volume {
        subtype: "negative_part",
        options: &[],
        ..super::PLACEMENT_VOLUME
    };
    super::super::compare_project_with_native(
        "belt-placement-negative-two-slots",
        with_slots(&with_volumes(super::ACROSS, &[cutter]), 2),
        |native| uses_only_slot(native, 0, 2),
    );
}

fn with_slots(input: &[u8], slots: usize) -> Vec<u8> {
    super::super::rewrite_project(input, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        super::super::multi_filament::configure_filaments(&mut config, slots);
        serde_json::to_vec(&config).unwrap()
    })
}

pub(super) fn uses_only_slot(native: &str, active: usize, configured: usize) {
    let tools = native
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
        .filter_map(|line| {
            line.strip_prefix('T')?
                .split_ascii_whitespace()
                .next()?
                .parse::<usize>()
                .ok()
        })
        .collect::<Vec<_>>();
    assert_eq!(tools, [active]);
    let usage = native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .expect("Native filament usage");
    let amounts: Vec<f64> = usage
        .split(',')
        .map(|amount| amount.trim().parse().unwrap())
        .collect();
    assert_eq!(amounts.len(), configured);
    for (slot, amount) in amounts.into_iter().enumerate() {
        if slot == active {
            assert!(amount > 0.0);
        } else {
            assert_eq!(amount, 0.0);
        }
    }
    assert!(!native.lines().any(|line| line == ";TYPE:Prime tower"));
}
