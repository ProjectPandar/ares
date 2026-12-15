use super::resaved;

fn records(xml: &[u8]) -> Vec<&str> {
    std::str::from_utf8(xml)
        .unwrap()
        .lines()
        .filter(|line| line.trim_start().starts_with("<filament "))
        .collect()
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
            assert_eq!(expected, records(ares), "physical records for {fixture}");
        },
    );
}

#[test]
fn cluster_keeps_the_logical_nozzle_ids() {
    compare(
        "filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf",
        3,
    );
}

#[test]
fn mixed_flow_uses_each_groups_volume_type() {
    compare("cli-nozzle-volume-type/h2c-mixed-flow.3mf", 2);
}

#[test]
fn second_head_keeps_its_exact_diameter() {
    compare("model-instance-label-allocation/build-allocation.3mf", 1);
}

#[test]
fn sequential_print_uses_the_plate_assignment() {
    compare("filament-group-sequential/by-object.3mf", 1);
}

#[test]
fn single_head_preserves_a_nonstandard_diameter() {
    compare(
        "clipper-wrapper-geometry/coincident-width-overhang-intersections.3mf",
        1,
    );
}
