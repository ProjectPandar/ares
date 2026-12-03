use std::fs;

use crate::{
    OrcaRunner, golden,
    runner::{application, native_api_cli::NativeCase},
};

#[test]
fn fixed_mix_alternates_physical_filaments_on_whole_layers() {
    compare(
        "alternating",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/alternating.3mf"),
        |gcode| {
            let layers: Vec<_> = gcode.split("; CHANGE_LAYER\n").skip(1).collect();
            assert!(layers.len() > 2);
            for layer in &layers {
                let height: f64 = layer
                    .lines()
                    .nth(1)
                    .unwrap()
                    .strip_prefix("; LAYER_HEIGHT: ")
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!((height - 0.2).abs() < 0.000002, "height {height}");
            }
            for (index, layer) in layers.iter().enumerate().skip(1) {
                let expected = if index % 2 == 0 { "T0" } else { "T1" };
                assert_eq!(body_tools(layer).collect::<Vec<_>>(), [expected]);
            }
        },
    );
}

#[test]
fn fixed_mix_prints_unsnapped_sublayers_in_physical_tool_order() {
    compare(
        "fixed-split",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-split.3mf"),
        |gcode| {
            let (start, body) = gcode.split_once("; CHANGE_LAYER\n").unwrap();
            let mut layers = body.split("; CHANGE_LAYER\n");
            assert!(start.lines().any(|line| line.starts_with("M620 S1A ")));
            assert!(layer_heights(layers.next().unwrap()).eq([0.2]));
            let early = layers.next().unwrap();
            for layer in [early, layers.last().unwrap()] {
                let (_, lower) = layer.split_once("\nT0\n").unwrap();
                let (lower, upper) = lower.split_once("\nT1\n").unwrap();
                assert!(wall_islands_at_height(lower, "0.054").contains(&true));
                assert!(wall_islands_at_height(upper, "0.146").contains(&true));
            }
        },
    );
}

#[test]
fn fixed_mix_keeps_whole_layers_when_splitting_is_disabled() {
    compare(
        "fixed-whole",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/fixed-whole.3mf"),
        |gcode| {
            assert!(layer_heights(gcode).all(|height| height >= 0.2 - 0.000002));
            assert!(body_tools(gcode).any(|tool| tool == "T0"));
            assert!(body_tools(gcode).any(|tool| tool == "T1"));
        },
    );
}

#[test]
fn physical_filament_prints_with_unused_configured_slots() {
    compare(
        "physical-control",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/physical-control.3mf"),
        |gcode| {
            assert!(gcode.lines().any(|line| line == "; filament: 1"));
            let (_, body) = gcode.split_once("; CHANGE_LAYER\n").unwrap();
            assert!(body_tools(body).all(|tool| tool == "T0"));
        },
    );
}

#[test]
fn linear_gradient_prints_complementary_sublayers_above_first_layer() {
    compare(
        "gradient",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient.3mf"),
        |gcode| {
            let mut layers = gcode.split("; CHANGE_LAYER\n").skip(1);
            let first = layers.next().unwrap();
            assert_eq!(layer_heights(first).collect::<Vec<_>>(), [0.2]);
            assert_eq!(body_tools(first).count(), 0);

            let early = layers.next().unwrap();
            let last = layers.last().unwrap();
            let early_heights: Vec<_> = layer_heights(early).skip(1).collect();
            let last_heights: Vec<_> = layer_heights(last).skip(1).collect();
            for heights in [&early_heights, &last_heights] {
                assert_eq!(heights.len(), 2);
                assert!((heights.iter().sum::<f64>() - 0.2).abs() < 0.000002);
            }
            assert!(early_heights[0] > early_heights[1]);
            assert!(last_heights[0] < last_heights[1]);
            assert_eq!(body_tools(early).collect::<Vec<_>>(), ["T1"]);
            assert_eq!(body_tools(last).collect::<Vec<_>>(), ["T0", "T1"]);
        },
    );
}

#[test]
fn mixed_gradient_keeps_type1_tower_and_prints_model_sublayers() {
    compare(
        "gradient-tower",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/gradient-tower.3mf"),
        |gcode| {
            assert!(gcode.lines().any(|line| line == "; enable_prime_tower = 1"));
            let tower_tools: Vec<_> = gcode
                .split("; WIPE_TOWER_START\n")
                .skip(1)
                .flat_map(|block| body_tools(block.split_once("; WIPE_TOWER_END\n").unwrap().0))
                .collect();
            assert!(tower_tools.contains(&"T0") && tower_tools.contains(&"T1"));
            assert!(!tower_tools.contains(&"T2"));

            let early = gcode.split("; CHANGE_LAYER\n").nth(2).unwrap();
            let model_heights: Vec<_> = early
                .split("; WIPE_TOWER_START\n")
                .enumerate()
                .flat_map(|(index, chunk)| {
                    let model = if index == 0 {
                        chunk
                    } else {
                        chunk.split_once("; WIPE_TOWER_END\n").unwrap().1
                    };
                    layer_heights(model).filter(|&height| height < 0.19)
                })
                .collect();
            assert_eq!(model_heights.len(), 2);
            assert!(model_heights[0] > model_heights[1] && model_heights[1] > 0.0);
            assert!((model_heights.iter().sum::<f64>() - 0.2).abs() < 0.000002);
        },
    );
}

#[test]
fn single_physical_filament_disables_requested_prime_tower() {
    compare(
        "physical-tower-requested",
        include_bytes!(
            "../../../../tests/parity/mixed-filament-runtime/physical-tower-requested.3mf"
        ),
        |gcode| {
            assert!(gcode.lines().any(|line| line == "; enable_prime_tower = 0"));
            assert!(!gcode.contains("; WIPE_TOWER_START\n"));
        },
    );
}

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

#[test]
fn solid_infill_approach_and_wipe_match_native_coordinates() {
    compare(
        "infill-approach-coordinate",
        include_bytes!(
            "../../../../tests/parity/mixed-filament-runtime/infill-approach-coordinate.3mf"
        ),
        |gcode| {
            assert!(gcode.contains("; FEATURE: Internal solid infill\n"));
            assert!(gcode.contains("; WIPE_START\n"));
        },
    );
}

#[test]
fn mixed_objects_with_different_layer_grids_print_independent_gradients() {
    compare(
        "multi-unequal",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-unequal.3mf"),
        |gcode| assert_sublayer_heights(gcode, "0.36", &["0.133667", "0.0263333"]),
    );
}

#[test]
fn physical_only_layers_on_the_mixed_object_restart_its_gradient() {
    compare(
        "multi-owned-gap",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-owned-gap.3mf"),
        |gcode| assert_sublayer_heights(gcode, "4.2", &["0.163", "0.037"]),
    );
}

#[test]
fn layers_belonging_only_to_another_object_do_not_restart_the_gradient() {
    compare(
        "multi-gap-control",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf"),
        |gcode| assert_sublayer_heights(gcode, "4.2", &["0.0758621", "0.124138"]),
    );
}

#[test]
fn unpainted_mixed_object_prints_both_gradient_components() {
    compare(
        "paint-control",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/paint-control.3mf"),
        |gcode| assert_sublayer_heights(gcode, "0.4", &["0.2", "0.167586", "0.0324138"]),
    );
}

#[test]
fn physical_paint_keeps_full_height_alongside_gradient_sublayers() {
    compare(
        "painted-gradient",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/painted-gradient.3mf"),
        |gcode| assert_sublayer_heights(gcode, "0.4", &["0.2", "0.167586", "0.2", "0.0324138"]),
    );
}

#[test]
fn mixed_sublayer_prints_disjoint_islands_in_native_order() {
    compare(
        "parts-control",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/parts-control.3mf"),
        |gcode| {
            let (_, layer) = gcode.split_once("; Z_HEIGHT: 0.4\n").unwrap();
            let (layer, _) = layer.split_once("; CHANGE_LAYER\n").unwrap();
            let (lower, upper) = layer.split_once("\nT1\n").unwrap();
            for (pass, height) in [(lower, "0.167586"), (upper, "0.0324138")] {
                let (_, body) = pass
                    .split_once(&format!("; LAYER_HEIGHT: {height}\n"))
                    .unwrap();
                let (body, _) = body.split_once("; stop printing object").unwrap();
                let mut islands = [false; 2];
                for motion in body.lines().filter_map(|line| line.strip_prefix("G1 X")) {
                    let mut axes = motion.split_ascii_whitespace();
                    let x = axes.next().unwrap().parse::<f64>().unwrap();
                    islands[usize::from(x >= 128.0)] |= axes
                        .filter_map(|axis| axis.strip_prefix('E'))
                        .any(|value| value.parse::<f64>().unwrap() > 0.0);
                }
                assert_eq!(islands, [true, true], "component height {height}");
            }
        },
    );
}

#[test]
fn per_part_mixed_gradient_prints_walls_at_each_parts_sublayer_height() {
    compare(
        "parts-gradient",
        include_bytes!("../../../../tests/parity/mixed-filament-runtime/parts-gradient.3mf"),
        |gcode| {
            let (_, layer) = gcode.split_once("; Z_HEIGHT: 0.4\n").unwrap();
            let (layer, _) = layer.split_once("; CHANGE_LAYER\n").unwrap();
            let (lower, upper) = layer.split_once("\nT1\n").unwrap();
            assert_eq!(wall_islands_at_height(lower, "0.165"), [true, false]);
            assert_eq!(wall_islands_at_height(lower, "0.167586"), [false, true]);
            assert_eq!(wall_islands_at_height(upper, "0.035"), [true, false]);
            assert_eq!(wall_islands_at_height(upper, "0.0324138"), [false, true]);
        },
    );
}

fn wall_islands_at_height(pass: &str, height: &str) -> [bool; 2] {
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

fn assert_sublayer_heights(gcode: &str, z: &str, expected: &[&str]) {
    let (_, layer) = gcode.split_once(&format!("; Z_HEIGHT: {z}\n")).unwrap();
    let layer = layer.split("; CHANGE_LAYER\n").next().unwrap();
    let heights = layer
        .lines()
        .filter_map(|line| line.strip_prefix("; LAYER_HEIGHT: "))
        .collect::<Vec<_>>();
    assert!(heights.ends_with(expected), "at Z {z}: {heights:?}");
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

fn layer_heights(gcode: &str) -> impl Iterator<Item = f64> {
    gcode
        .lines()
        .filter_map(|line| line.strip_prefix("; LAYER_HEIGHT: "))
        .map(|height| height.parse().unwrap())
}

fn body_tools(gcode: &str) -> impl Iterator<Item = &str> {
    gcode
        .lines()
        .filter(|line| matches!(*line, "T0" | "T1" | "T2"))
}

fn compare(label: &str, project: &[u8], assert_activity: impl Fn(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let reference = NativeCase::slice(&runner, project, &format!("mixed-filament-{label}-"));
    assert_activity(&reference.native);
    let destination = reference.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&destination)
        .arg(reference.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(reference.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(reference.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "CLI at {:?}", reference.root);
    let actual = fs::read(destination).unwrap();
    golden::compare_ordered_bytes_generator_only(reference.native.as_bytes(), &actual)
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", reference.root));
    assert_activity(std::str::from_utf8(&actual).unwrap());
}
