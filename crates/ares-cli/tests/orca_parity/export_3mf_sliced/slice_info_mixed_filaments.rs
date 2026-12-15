use super::resaved;

fn records(xml: &[u8]) -> Vec<&str> {
    let mut mixed = Vec::new();
    let mut after_filament = false;
    for line in std::str::from_utf8(xml).unwrap().lines() {
        if line.trim_start().starts_with("<mixed_filament ") {
            assert!(after_filament, "misplaced mixed record {line}");
            mixed.push(line);
        } else {
            after_filament = line.trim_start().starts_with("<filament ");
            assert!(!after_filament || mixed.is_empty());
        }
    }
    mixed
}

fn compare(fixture: &str, count: usize) {
    resaved::compare(
        fixture,
        "1",
        &[],
        "Metadata/slice_info.config",
        |native, ares| {
            let expected = records(native);
            assert_eq!(expected.len(), count);
            assert_eq!(expected, records(ares), "mixed records for {fixture}");
        },
    );
}

#[test]
fn alternating_components_emit_one_virtual_slot() {
    compare("mixed-filament-runtime/alternating.3mf", 1);
}

#[test]
fn split_slots_keep_id_order_and_component_order() {
    compare("mixed-filament-runtime/multi-fixed-two-slots.3mf", 2);
}

#[test]
fn sequential_objects_emit_the_plate_union() {
    compare(
        "by-object-filament-header/mixed-parts-by-object-tower.3mf",
        1,
    );
}

#[test]
fn automatic_grouping_preserves_the_used_slot() {
    compare("h2c-static-flush-mixed-slot/active-mixed.3mf", 1);
}

#[test]
fn automatic_grouping_omits_the_unused_slot() {
    compare("h2c-static-flush-mixed-slot/unused-mixed.3mf", 0);
}

#[test]
fn unused_infill_slot_has_no_record() {
    compare("mixed-filament-runtime/infill-approach-coordinate.3mf", 0);
}
