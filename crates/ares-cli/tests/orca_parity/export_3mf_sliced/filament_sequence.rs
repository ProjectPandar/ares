use super::resaved;

fn compare(fixture: &str) {
    resaved::compare(
        fixture,
        "1",
        &[],
        "Metadata/filament_sequence.json",
        |native, ares| {
            assert_eq!(
                std::str::from_utf8(native).unwrap(),
                std::str::from_utf8(ares).unwrap(),
                "filament sequence for {fixture}"
            );
        },
    );
}

#[test]
fn changes_on_one_nozzle_keep_each_filament_transition() {
    compare("validation/exclude-outline-identity.3mf");
}

#[test]
fn reversed_heads_follow_the_layer_tool_order() {
    compare("filament-group-flush-mechanisms/h2c_auto_flush_two_filaments_no_tower.3mf");
}

#[test]
fn assignment_includes_the_unused_second_slot() {
    compare("closest-lines/single.3mf");
}

#[test]
fn unused_mixed_filament_keeps_its_physical_assignment() {
    compare("h2c-static-flush-mixed-slot/unused-mixed.3mf");
}

#[test]
fn sequential_objects_sharing_one_tool_keep_the_complete_assignment() {
    compare("no-move-z-lift/by-object-same-tool.3mf");
}

#[test]
fn consecutive_layers_using_one_filament_emit_one_entry() {
    compare("adaptive-cubic-bodies/k1-adaptive.3mf");
}
