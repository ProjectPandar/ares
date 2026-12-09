use super::{body_tools, compare, layer_heights};

mod per_part_by_object;
#[path = "per_part_type1_tower.rs"]
mod per_part_type1_tower;
#[path = "per_part_type2_tower.rs"]
mod per_part_type2_tower;

#[test]
fn fixed_mix_splits_two_object_grids_at_the_shared_slot_height() {
    compare(
        "multi-unequal-split",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/multi-unequal-split.3mf"
        ),
        |gcode| {
            let first = model_layer(gcode, "0.2");
            assert!(layer_heights(first).eq([0.2]));
            assert!(body_tools(first).next().is_none());
            for (z, low, high) in [("0.36", "0.0432", "0.1168"), ("0.4", "0.0108", "0.0292")] {
                let layer = model_layer(gcode, z);
                let (_, lower) = layer.split_once("\nT0\n").unwrap();
                let (lower, upper) = lower.split_once("\nT1\n").unwrap();
                assert!(
                    wall_islands_at_height(lower, low).contains(&true),
                    "Z {z}: T0"
                );
                assert!(
                    wall_islands_at_height(upper, high).contains(&true),
                    "Z {z}: T1"
                );
            }
        },
    );
}

#[test]
fn fixed_mix_keeps_two_object_grids_whole_when_splitting_is_disabled() {
    compare(
        "multi-unequal-whole",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/multi-unequal-whole.3mf"
        ),
        |gcode| {
            let earlier = model_layer(gcode, "0.36");
            let later = model_layer(gcode, "0.4");
            assert!(layer_heights(earlier).eq([0.16]));
            assert!(layer_heights(later).eq([0.04, 0.2]));
            assert!(body_tools(earlier).eq(["T0"]));
            assert!(body_tools(later).eq(["T1"]));
        },
    );
}

#[test]
fn fixed_mix_splits_three_object_grids_at_the_shared_slot_height() {
    compare(
        "grid-3-split",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/grid-3-split.3mf"),
        |gcode| {
            assert_fixed_wall_pair(gcode, "0.32", "0.0324", "0.0876");
            assert_fixed_wall_pair(gcode, "0.36", "0.0108", "0.0292");
        },
    );
}

#[test]
fn fixed_mix_splits_four_object_grids_at_the_shared_slot_height() {
    compare(
        "grid-4-split",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/grid-4-split.3mf"),
        |gcode| {
            assert_fixed_wall_pair(gcode, "0.34", "0.0054", "0.0146");
            assert_fixed_wall_pair(gcode, "0.36", "0.0054", "0.0146");
        },
    );
}

#[test]
fn fixed_mix_keeps_three_object_grids_whole_when_splitting_is_disabled() {
    compare(
        "grid-3-whole",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/grid-3-whole.3mf"),
        |gcode| {
            let layer = model_layer(gcode, "0.36");
            assert!(layer_heights(layer).eq([0.04, 0.16]));
            assert!(body_tools(layer).eq(["T1"]));
        },
    );
}

#[test]
fn fixed_mix_keeps_four_object_grids_whole_when_splitting_is_disabled() {
    compare(
        "grid-4-whole",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/grid-4-whole.3mf"),
        |gcode| {
            let layer = model_layer(gcode, "0.34");
            assert!(layer_heights(layer).eq([0.02, 0.14]));
            assert!(body_tools(layer).eq(["T1"]));
        },
    );
}

#[test]
fn fixed_mix_carries_object_end_label_between_slots_on_one_tool() {
    compare(
        "multi-fixed-two-slots",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/multi-fixed-two-slots.3mf"
        ),
        |gcode| {
            let (_, lower) = model_layer(gcode, "1").split_once("\nT0\n").unwrap();
            let (lower, _) = lower.split_once("\nT1\n").unwrap();
            let (_, next_object) = lower
                .split_once("; printing object Object 1 id:0 copy 0\n")
                .unwrap();
            let (transition, _) = next_object
                .split_once("; start printing object, unique label id: 45\n")
                .unwrap();
            assert!(
                transition
                    .ends_with("; WIPE_END\n; stop printing object, unique label id: 56\nM625\n")
            );
        },
    );
}

#[test]
fn fixed_mix_flushes_the_last_label_with_one_active_slot() {
    compare(
        "multi-fixed-single-active-slot",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/multi-fixed-single-active-slot.3mf"
        ),
        |gcode| {
            let (_, lower) = model_layer(gcode, "1").split_once("\nT0\n").unwrap();
            let (lower, _) = lower.split_once("\nT1\n").unwrap();
            assert!(lower.contains("; stop printing object, unique label id: 56\nM625\n"));
        },
    );
}

#[test]
fn fixed_mix_splits_three_components_in_physical_tool_order() {
    compare(
        "three-components-split",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/three-components-split.3mf"
        ),
        |gcode| {
            let (startup, _) = gcode.split_once("; CHANGE_LAYER\n").unwrap();
            assert!(startup.lines().any(|line| line.starts_with("M620 S2A ")));
            assert!(layer_heights(model_layer(gcode, "0.2")).eq([0.2]));
            let layer = model_layer(gcode, "0.4");
            assert!(body_tools(layer).eq(["T0", "T1", "T2"]));
            let (_, lower) = layer.split_once("\nT0\n").unwrap();
            let (lower, middle) = lower.split_once("\nT1\n").unwrap();
            let (middle, upper) = middle.split_once("\nT2\n").unwrap();
            for (pass, height) in [(lower, "0.038"), (middle, "0.06"), (upper, "0.102")] {
                assert!(wall_islands_at_height(pass, height).contains(&true));
            }
        },
    );
}

#[test]
fn fixed_mix_keeps_three_components_whole_when_splitting_is_disabled() {
    compare(
        "three-components-whole",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/three-components-whole.3mf"
        ),
        |gcode| {
            let (_, body) = gcode.split_once("; CHANGE_LAYER\n").unwrap();
            assert!(layer_heights(body).all(|height| height >= 0.2 - 0.000002));
            for tool in ["T0", "T1", "T2"] {
                assert!(body_tools(body).any(|active| active == tool));
            }
        },
    );
}

#[test]
fn fixed_mix_prints_sublayers_alongside_type1_tower() {
    compare(
        "fixed-split-tower",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/fixed-split-tower.3mf"),
        |gcode| {
            let layer = model_layer(gcode, "0.4");
            assert!(body_tools(layer).eq(["T0", "T1"]));
            let (_, lower) = layer.split_once("\nT0\n").unwrap();
            let (lower, upper) = lower.split_once("\nT1\n").unwrap();
            for (pass, height) in [(lower, "0.054"), (upper, "0.146")] {
                assert!(pass.contains("; WIPE_TOWER_END\n"));
                assert!(wall_islands_at_height(pass, height).contains(&true));
            }
            assert!(layer.contains("; LAYER_HEIGHT: 0.200000\n; FEATURE: Prime tower\n"));
        },
    );
}

#[test]
fn fixed_mix_prints_whole_layers_alongside_type1_tower() {
    compare(
        "fixed-whole-tower",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/fixed-whole-tower.3mf"),
        |gcode| {
            assert!(gcode.contains("; WIPE_TOWER_START\n"));
            assert!(layer_heights(gcode).all(|height| height >= 0.2 - 0.000002));
            assert!(body_tools(gcode).any(|tool| tool == "T0"));
            assert!(body_tools(gcode).any(|tool| tool == "T1"));
        },
    );
}

#[test]
fn fixed_mix_fits_type2_tower_at_the_bed_edge() {
    compare(
        "type2-fit-edge",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/type2-fit-edge.3mf"),
        |gcode| {
            assert!(gcode.lines().any(|line| line == "; wipe_tower_y = 173.694"));
            assert!(gcode.contains("; WIPE_TOWER_START\n"));
            assert!(gcode.lines().any(|line| line == ";HEIGHT:0.054"));
            assert!(gcode.lines().any(|line| line == ";HEIGHT:0.146"));
        },
    );
}

#[test]
fn fixed_mix_keeps_type2_tower_at_a_printable_position() {
    compare(
        "type2-fit-interior",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/type2-fit-interior.3mf"),
        |gcode| {
            assert!(gcode.lines().any(|line| line == "; wipe_tower_y = 150"));
            assert!(gcode.contains("; WIPE_TOWER_START\n"));
        },
    );
}

#[test]
fn fixed_mix_prints_without_the_type2_tower_at_the_bed_edge() {
    compare(
        "type2-fit-disabled",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/type2-fit-disabled.3mf"),
        |gcode| {
            assert!(gcode.lines().any(|line| line == "; wipe_tower_y = 220"));
            assert!(!gcode.contains("; WIPE_TOWER_START\n"));
        },
    );
}

#[test]
fn fixed_mix_splits_sublayers_by_object() {
    compare(
        "sequential-fixed-split",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/sequential-fixed-split.3mf"
        ),
        |gcode| {
            assert!(gcode.contains("M620 S1A   ; switch material if AMS exist\n"));
            let layer = model_layer(gcode, "0.4");
            let (_, tools) = layer.split_once("\nT0\n").unwrap();
            let (lower, upper) = tools.split_once("\nT1\n").unwrap();
            assert!(wall_islands_at_height(lower, "0.054").contains(&true));
            assert!(wall_islands_at_height(upper, "0.146").contains(&true));
        },
    );
}

#[test]
fn fixed_mix_keeps_whole_layers_by_object() {
    compare(
        "sequential-fixed-whole",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/sequential-fixed-whole.3mf"
        ),
        |gcode| {
            assert!(layer_heights(gcode).all(|height| height >= 0.2 - 0.000002));
            assert!(body_tools(gcode).any(|tool| tool == "T0"));
            assert!(body_tools(gcode).any(|tool| tool == "T1"));
        },
    );
}

#[test]
fn fixed_mix_splits_sublayers_by_layer_with_physical_surfaces() {
    compare(
        "fixed-split-physical-surfaces",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/fixed-split-physical-surfaces.3mf"
        ),
        |gcode| assert!(layer_heights(model_layer(gcode, "0.4")).eq([0.2, 0.054, 0.146])),
    );
}

#[test]
fn fixed_mix_keeps_whole_layers_by_layer_with_physical_surfaces() {
    compare(
        "fixed-whole-physical-surfaces",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/fixed-whole-physical-surfaces.3mf"
        ),
        |gcode| assert!(layer_heights(model_layer(gcode, "0.4")).eq([0.2])),
    );
}

#[test]
fn fixed_mix_splits_empty_ratios_equally() {
    compare(
        "fixed-empty-ratio-split",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/fixed-empty-split.3mf"),
        assert_equal_sublayers,
    );
}

#[test]
fn fixed_mix_splits_explicit_equal_ratios_equally() {
    compare(
        "fixed-equal-ratio-split",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/fixed-equal-split.3mf"),
        assert_equal_sublayers,
    );
}

#[test]
fn fixed_mix_keeps_whole_layers_with_empty_ratios() {
    compare(
        "fixed-empty-ratio-whole",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/fixed-empty-whole.3mf"),
        |gcode| assert!(layer_heights(model_layer(gcode, "0.4")).eq([0.2])),
    );
}

#[test]
fn fixed_mix_keeps_whole_layers_with_explicit_equal_ratios() {
    compare(
        "fixed-equal-ratio-whole",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/fixed-equal-whole.3mf"),
        |gcode| assert!(layer_heights(model_layer(gcode, "0.4")).eq([0.2])),
    );
}

fn assert_equal_sublayers(gcode: &str) {
    let layer = model_layer(gcode, "0.4");
    assert!(layer_heights(layer).eq([0.2, 0.1]));
    assert!(body_tools(layer).eq(["T0", "T1"]));
    assert_eq!(layer.matches("; FEATURE: Outer wall\n").count(), 2);
}

fn assert_fixed_wall_pair(gcode: &str, z: &str, low: &str, high: &str) {
    let first = model_layer(gcode, "0.2");
    assert!(layer_heights(first).eq([0.2]));
    assert!(body_tools(first).next().is_none());
    let layer = model_layer(gcode, z);
    let (_, lower) = layer.split_once("\nT0\n").unwrap();
    let (lower, upper) = lower.split_once("\nT1\n").unwrap();
    assert!(
        wall_islands_at_height(lower, low).contains(&true),
        "Z {z} T0"
    );
    assert!(
        wall_islands_at_height(upper, high).contains(&true),
        "Z {z} T1"
    );
}

fn model_layer<'a>(gcode: &'a str, z: &str) -> &'a str {
    let (_, layer) = gcode.split_once(&format!("; Z_HEIGHT: {z}\n")).unwrap();
    layer.split_once("; CHANGE_LAYER\n").unwrap().0
}

pub(super) fn wall_islands_at_height(pass: &str, height: &str) -> [bool; 2] {
    let mut wall = false;
    let mut matching_height = false;
    let mut islands = [false; 2];
    for line in pass.lines() {
        if let Some(feature) = line.strip_prefix("; FEATURE: ") {
            wall = matches!(feature, "Inner wall" | "Outer wall");
        }
        if let Some(value) = line.strip_prefix("; LAYER_HEIGHT: ") {
            matching_height = value == height;
        }
        if !wall || !matching_height {
            continue;
        }
        let Some(motion) = line.strip_prefix("G1 X") else {
            continue;
        };
        let mut axes = motion.split_ascii_whitespace();
        let x = axes.next().unwrap().parse::<f64>().unwrap();
        islands[usize::from(x >= 128.0)] |= axes
            .filter_map(|axis| axis.strip_prefix('E'))
            .any(|value| value.parse::<f64>().unwrap() > 0.0);
    }
    islands
}
