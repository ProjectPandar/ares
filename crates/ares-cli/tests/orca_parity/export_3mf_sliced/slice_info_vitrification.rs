use super::resaved;

fn warnings(xml: &[u8]) -> Vec<&str> {
    std::str::from_utf8(xml)
        .unwrap()
        .lines()
        .filter(|line| line.trim_start().starts_with("<warning "))
        .collect()
}

fn compare(fixture: &str, following: usize) {
    resaved::compare(
        fixture,
        "1",
        &[],
        "Metadata/slice_info.config",
        |native, ares| {
            let expected = warnings(native);
            assert_eq!(expected.len(), 1 + following);
            assert!(expected[0].contains("bed_temperature_too_high_than_filament"));
            assert_eq!(
                expected,
                warnings(ares),
                "bed temperature warning for {fixture}"
            );
        },
    );
}

#[test]
fn second_filament_uses_the_shared_threshold_at_equality() {
    compare(
        "sequential-first-layer-nozzle-temperature/second-tool.3mf",
        0,
    );
}

#[test]
fn bed_warning_precedes_the_sequential_warning() {
    compare(
        "by-object-filament-header/mixed-parts-by-object-tower.3mf",
        1,
    );
}

#[test]
fn bed_warning_precedes_the_traditional_pair() {
    compare("modifier-feature-filament/outer_wall.3mf", 2);
}
