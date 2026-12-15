use super::resaved;

fn records(xml: &[u8]) -> Vec<&str> {
    std::str::from_utf8(xml)
        .unwrap()
        .lines()
        .filter(|line| line.trim_start().starts_with("<warning "))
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
            assert_eq!(expected, records(ares), "ordered warnings for {fixture}");
        },
    );
}

#[test]
fn traditional_fallback_keeps_the_compatibility_pair() {
    compare("bbl-type1-tower/h2c-0.6-two-heads.3mf", 2);
}

#[test]
fn bed_temperature_precedes_both_timelapse_warnings() {
    compare("modifier-feature-filament/outer_wall.3mf", 3);
}

#[test]
fn supported_two_head_print_omits_the_pair() {
    compare("acceleration-jerk-variants/endpoint-contact.3mf", 0);
}

#[test]
fn sequential_print_keeps_bed_and_sequence_warnings() {
    compare(
        "by-object-filament-header/mixed-parts-by-object-tower.3mf",
        2,
    );
}
