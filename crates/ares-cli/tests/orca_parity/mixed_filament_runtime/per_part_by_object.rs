use super::{compare, model_layer, wall_islands_at_height};

#[test]
fn per_part_gradient_prints_distinct_sublayers_by_object() {
    compare(
        "parts-seq-gradient",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-seq-gradient.3mf"),
        assert_per_part_sublayers,
    );
}

#[test]
fn object_gradient_prints_shared_sublayers_by_object() {
    compare(
        "parts-seq-control",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-seq-control.3mf"),
        assert_shared_sublayers,
    );
}

#[test]
fn per_part_gradient_prints_distinct_sublayers_by_layer_with_physical_surfaces() {
    compare(
        "parts-layer-gradient-surfaces",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/parts-layer-gradient-surfaces.3mf"
        ),
        assert_per_part_sublayers,
    );
}

#[test]
fn object_gradient_prints_shared_sublayers_by_layer_with_physical_surfaces() {
    compare(
        "parts-layer-control-surfaces",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/parts-layer-control-surfaces.3mf"
        ),
        assert_shared_sublayers,
    );
}

fn assert_per_part_sublayers(gcode: &str) {
    let (lower, upper) = component_passes(gcode);
    assert_eq!(wall_islands_at_height(lower, "0.165"), [true, false]);
    assert_eq!(wall_islands_at_height(lower, "0.167586"), [false, true]);
    assert_eq!(wall_islands_at_height(upper, "0.035"), [true, false]);
    assert_eq!(wall_islands_at_height(upper, "0.0324138"), [false, true]);
}

fn assert_shared_sublayers(gcode: &str) {
    let (lower, upper) = component_passes(gcode);
    assert_eq!(wall_islands_at_height(lower, "0.167586"), [true, true]);
    assert_eq!(wall_islands_at_height(upper, "0.0324138"), [true, true]);
}

fn component_passes(gcode: &str) -> (&str, &str) {
    let (_, passes) = model_layer(gcode, "0.4").split_once("\nT0\n").unwrap();
    passes.split_once("\nT1\n").unwrap()
}
