use super::resaved;

fn vectors(xml: &[u8]) -> Vec<&str> {
    std::str::from_utf8(xml)
        .unwrap()
        .lines()
        .filter(|line| {
            matches!(
                line.split('"').nth(1),
                Some(
                    "extruder_type"
                        | "nozzle_volume_type"
                        | "nozzle_diameters"
                        | "filament_maps"
                        | "limit_filament_maps"
                )
            )
        })
        .collect()
}

fn compare(fixture: &str) {
    resaved::compare(
        fixture,
        "1",
        &[],
        "Metadata/slice_info.config",
        |native, ares| {
            let expected = vectors(native);
            assert_eq!(expected.len(), 5);
            assert_eq!(expected, vectors(ares), "plate vectors for {fixture}");
        },
    );
}

#[test]
fn two_diameters_keep_singleton_type_vectors() {
    compare("acceleration-jerk-variants/endpoint-contact.3mf");
}

#[test]
fn bowden_head_follows_direct_drive() {
    compare("modifier-feature-filament/control.3mf");
}

#[test]
fn hybrid_head_keeps_its_volume_type() {
    compare("h2c-manual-hybrid/mixed-high-flow.3mf");
}

#[test]
fn automatic_grouping_replaces_the_project_map() {
    compare("filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf");
}

#[test]
fn tpu_excludes_the_left_head() {
    compare("bbl-type1-tower/h2c-0.8-right-tpu.3mf");
}

#[test]
fn four_heads_use_the_first_clear_bit_for_each_printed_slot() {
    compare("imex-plate-routing/iqex-mirror-primary-and-span.3mf");
}

#[test]
fn unused_slot_keeps_a_zero_limit() {
    compare("sequential-incoming-tool-prime/same-tool-mask.3mf");
}

#[test]
fn project_map_fallback_can_be_shorter_than_runtime_limits() {
    compare("validation/exclude-outline-identity.3mf");
}

#[test]
fn geometric_mask_marks_left_object_paths() {
    compare(
        "filament-group-flush-geometry/x2d_pla_auto_map_first_head_area_excludes_left_object.3mf",
    );
}

#[test]
fn geometric_mask_marks_right_object_paths() {
    compare(
        "filament-group-flush-geometry/x2d_pla_auto_map_first_head_area_excludes_right_object.3mf",
    );
}

#[test]
fn geometric_mask_marks_paths_outside_models() {
    compare("filament-group-flush-restriction-pairs/x2d_pla_second_head_area_outside_models.3mf");
}
