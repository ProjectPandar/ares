use super::{compare, model_layer, wall_islands_at_height};

#[test]
fn per_part_gradient_prints_distinct_sublayers_with_type1_tower() {
    compare(
        "parts-tower",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-tower.3mf"),
        |gcode| {
            let (lower, upper) = tower_and_model_passes(gcode);
            assert_eq!(wall_islands_at_height(lower, "0.165"), [true, false]);
            assert_eq!(wall_islands_at_height(lower, "0.167586"), [false, true]);
            assert_eq!(wall_islands_at_height(upper, "0.035"), [true, false]);
            assert_eq!(wall_islands_at_height(upper, "0.0324138"), [false, true]);
        },
    );
}

#[test]
fn object_gradient_prints_shared_sublayers_with_type1_tower() {
    compare(
        "parts-control-tower",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/parts-control-tower.3mf"
        ),
        |gcode| {
            let (lower, upper) = tower_and_model_passes(gcode);
            assert_eq!(wall_islands_at_height(lower, "0.167586"), [true, true]);
            assert_eq!(wall_islands_at_height(upper, "0.0324138"), [true, true]);
        },
    );
}

fn tower_and_model_passes(gcode: &str) -> (&str, &str) {
    let layer = model_layer(gcode, "0.4");
    let (lower, upper) = layer.split_once("\nT1\n").unwrap();
    for pass in [lower, upper] {
        assert!(pass.contains("; LAYER_HEIGHT: 0.200000\n; FEATURE: Prime tower\n"));
        assert!(pass.contains("; WIPE_TOWER_START\n"));
    }
    (lower, upper)
}
