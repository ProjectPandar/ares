use super::compare;

#[test]
fn towerless_mixed_gradient_waits_for_the_incoming_filament_temperature() {
    compare(
        "gradient-temperature",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient-temperature.3mf"),
        |gcode| {
            assert!(!gcode.contains("; WIPE_TOWER_START\n"));
            assert_incoming_temperatures(first_physical_changes(gcode));
        },
    );
}

#[test]
fn towerless_mixed_gradient_uses_directional_flush_volumes() {
    compare(
        "gradient-flush",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient-flush.3mf"),
        |gcode| {
            assert!(!gcode.contains("; WIPE_TOWER_START\n"));
            assert_directional_flush(first_physical_changes(gcode));
        },
    );
}

#[test]
fn mixed_gradient_tower_combines_directional_flush_and_incoming_temperature() {
    compare(
        "gradient-all",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient-all.3mf"),
        |gcode| {
            let changes = first_physical_changes(gcode)
                .map(|change| change.split_once("; WIPE_TOWER_END\n").unwrap().0);
            assert_incoming_temperatures(changes);
            assert_directional_flush(changes);
        },
    );
}

fn first_physical_changes(gcode: &str) -> [&str; 2] {
    let (_, to_second) = gcode.split_once("\nT1\n").unwrap();
    let (to_second, to_first) = to_second.split_once("\nT0\n").unwrap();
    [to_second, to_first.split_once("\nT1\n").unwrap().0]
}

fn assert_incoming_temperatures(changes: [&str; 2]) {
    for (change, command) in changes.into_iter().zip(["M109 S230", "M109 S215"]) {
        assert!(change.lines().any(|line| line == command));
    }
}

fn assert_directional_flush(changes: [&str; 2]) {
    let [to_second, to_first] = changes.map(|change| {
        change
            .split("; FLUSH_START\n")
            .skip(1)
            .flat_map(|block| block.split_once("; FLUSH_END\n").unwrap().0.lines())
            .filter_map(|line| line.strip_prefix("G1 E"))
            .map(|line| {
                line.split_ascii_whitespace()
                    .next()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap()
            })
            .sum::<f64>()
    });
    assert!(to_first > to_second && to_second > 0.0);
}
