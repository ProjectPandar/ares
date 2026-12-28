use super::resaved;

fn records(xml: &[u8]) -> Vec<&str> {
    let mut nozzles = Vec::new();
    let mut after_nozzles = false;
    for line in std::str::from_utf8(xml).unwrap().lines() {
        let tag = line.trim_start();
        if tag.starts_with("<nozzle ") {
            assert!(!after_nozzles);
            nozzles.push(line);
        } else if tag.starts_with("<layer_filament_lists>") {
            after_nozzles = true;
        } else if tag.starts_with("<warning ")
            || tag.starts_with("<filament ")
            || tag.starts_with("<mixed_filament ")
        {
            assert!(nozzles.is_empty());
        }
    }
    nozzles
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
            assert_eq!(expected, records(ares), "used nozzles for {fixture}");
        },
    );
}

#[test]
fn used_group_without_a_volume_record_is_listed() {
    compare("non-tower-retraction/h2d-no-read.3mf", 2);
}

#[test]
fn logical_nozzles_on_one_extruder_remain_distinct() {
    compare(
        "filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf",
        3,
    );
}

#[test]
fn single_used_group_keeps_its_sparse_id() {
    compare("h2c-manual-hybrid/mixed-high-flow.3mf", 1);
}

#[test]
fn nozzle_diameter_comes_from_the_assigned_head() {
    compare("model-instance-label-allocation/build-allocation.3mf", 1);
}

#[test]
fn sequential_plate_lists_both_incoming_groups() {
    compare("filament-group-sequential/incoming-tool.3mf", 2);
}

#[test]
fn single_head_preserves_a_nonstandard_diameter() {
    compare(
        "clipper-wrapper-geometry/coincident-width-overhang-intersections.3mf",
        1,
    );
}

#[test]
fn manual_multi_nozzle_tpu_lists_its_assigned_nozzles() {
    compare("bbl-type1-tower/h2c-0.8-right-tpu.3mf", 2);
}
