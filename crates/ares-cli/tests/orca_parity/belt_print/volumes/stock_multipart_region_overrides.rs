use super::super::{compare_project_with_native, rejects_project, rewrite_project};
use super::stock_multipart_slots::uses_only_slot;

const ONE_SLOT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-along-belt-one-slot.3mf"
);
const TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-along-belt-two-slots-slot2.3mf"
);

#[test]
fn prints_multipart_copies_with_a_region_override_using_only_the_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-copies-wall-override-two-slots-slot2",
        with_wall_override(TWO_SLOTS),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn prints_multipart_copies_with_a_region_override_using_one_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-copies-wall-override-one-slot",
        with_wall_override(ONE_SLOT),
        |native| uses_one_slot(native),
    );
}

#[test]
fn prints_multipart_copies_without_a_region_override_using_only_the_second_slot_on_stock_ir3_v2() {
    compare_project_with_native(
        "stock-ir3-v2-multipart-copies-no-override-two-slots-slot2",
        TWO_SLOTS.to_vec(),
        |native| uses_only_slot(native, 1, 2),
    );
}

#[test]
fn rejects_multipart_copies_with_a_region_override_using_two_slots_on_stock_ir3_v2() {
    rejects_project(Some("volumes"), with_two_used_slots(TWO_SLOTS));
}

fn uses_one_slot(native: &str) {
    let usage = native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .expect("Native filament usage");
    let amounts: Vec<f64> = usage
        .split(',')
        .map(|amount| amount.trim().parse().unwrap())
        .collect();
    assert_eq!(amounts.len(), 1);
    assert!(amounts[0] > 0.0);
    assert!(!native.lines().any(|line| line == ";TYPE:Prime tower"));
}

fn with_wall_override(input: &[u8]) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let marker = r#"<part id="3" subtype="normal_part">"#;
        assert_eq!(xml.matches(marker).count(), 1);
        xml.replace(
            marker,
            r#"<part id="3" subtype="normal_part"><metadata key="wall_loops" value="3"/>"#,
        )
        .into_bytes()
    })
}

fn with_two_used_slots(input: &[u8]) -> Vec<u8> {
    rewrite_project(input, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = String::from_utf8(bytes).unwrap();
        let marker = r#"<part id="3" subtype="normal_part">"#;
        assert_eq!(xml.matches(marker).count(), 1);
        xml.replace(
            marker,
            r#"<part id="3" subtype="normal_part"><metadata key="extruder" value="1"/>"#,
        )
        .into_bytes()
    })
}
