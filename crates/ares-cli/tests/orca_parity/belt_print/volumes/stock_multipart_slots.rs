use super::super::{compare_project, compare_project_with_native};

const SINGLE_PART_TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
);
const MULTIPART_ONE_SLOT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-multipart-one-slot.3mf");
const MULTIPART_TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/ir3-v2-multipart-two-slots.3mf");

#[test]
fn prints_single_part_with_an_unused_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-single-part-two-slots",
        SINGLE_PART_TWO_SLOTS.to_vec(),
        uses_only_first_slot,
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
        uses_only_first_slot,
    );
}

fn uses_only_first_slot(native: &str) {
    let tools = native
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
        .filter_map(|line| {
            line.strip_prefix('T')?
                .split_ascii_whitespace()
                .next()?
                .parse::<u32>()
                .ok()
        })
        .collect::<Vec<_>>();
    assert_eq!(tools, [0]);
    let usage = native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .expect("Native filament usage");
    let (first, second) = usage.split_once(',').expect("usage for two slots");
    assert!(first.trim().parse::<f64>().unwrap() > 0.0);
    assert_eq!(second.trim().parse::<f64>().unwrap(), 0.0);
    assert!(!native.lines().any(|line| line == ";TYPE:Prime tower"));
}
