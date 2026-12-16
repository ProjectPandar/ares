use super::{comparator::compare_members, resaved::compare_with_save_options};

const BY_OBJECT: &str = "filament-group-sequential/by-object.3mf";
const BY_LAYER: &str = "filament-group-sequential/by-layer.3mf";
const SLICE: &[&str] = &["--slice", "1"];

#[test]
fn by_object_export_uses_arranged_positions() {
    compare_with_save_options(BY_OBJECT, &[], SLICE, compare_members);
}

#[test]
fn incoming_tool_export_uses_arranged_positions() {
    compare_with_save_options(
        "filament-group-sequential/incoming-tool.3mf",
        &[],
        SLICE,
        compare_members,
    );
}

#[test]
fn shared_tool_export_uses_arranged_positions() {
    compare_with_save_options(
        "filament-group-sequential/shared-tool.3mf",
        &[],
        SLICE,
        compare_members,
    );
}

#[test]
fn by_layer_export_keeps_saved_positions() {
    compare_with_save_options(BY_LAYER, &[], SLICE, compare_members);
}

#[test]
fn clearance_check_runs_after_explicit_arrange_disable() {
    compare_with_save_options(
        BY_OBJECT,
        &[],
        &["--slice", "1", "--arrange", "0"],
        compare_members,
    );
}

fn compare_rod_height(height: &str) {
    compare_with_save_options(
        BY_LAYER,
        &[
            "--print-sequence",
            "by object",
            "--extruder-clearance-height-to-rod",
            height,
        ],
        SLICE,
        compare_members,
    );
}

#[test]
fn rounded_rod_height_triggers_arrangement() {
    compare_rod_height("47.4");
}

#[test]
fn exact_rod_height_keeps_saved_positions() {
    compare_rod_height("47.5");
}

#[test]
fn printer_override_after_resave_uses_refreshed_print_sequence() {
    compare_with_save_options(
        BY_OBJECT,
        &["--extruder-clearance-height-to-rod", "47.5"],
        SLICE,
        compare_members,
    );
}

#[test]
fn uptodate_reload_uses_refreshed_print_sequence() {
    compare_with_save_options(
        BY_OBJECT,
        &[],
        &["--slice", "1", "--uptodate"],
        compare_members,
    );
}

#[test]
fn by_layer_printer_override_keeps_saved_print_sequence() {
    compare_with_save_options(
        BY_LAYER,
        &["--extruder-clearance-height-to-rod", "47.5"],
        SLICE,
        compare_members,
    );
}
