use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

use super::{body_tools, wall_islands_at_height};

#[test]
fn per_part_curve_samples_each_tagged_volume() {
    compare(
        "part-curve",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-curve.3mf"),
        [["0.152383", "0.156437"], ["0.0476166", "0.0435631"]],
        Some(true),
    );
}

#[test]
fn object_curve_samples_both_parts_together() {
    compare(
        "object-curve",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-object-curve.3mf"),
        [["0.156437"; 2], ["0.0435631"; 2]],
        Some(false),
    );
}

#[test]
fn per_part_empty_curve_preserves_linear_volume_runs() {
    compare(
        "part-linear",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/parts-gradient.3mf"),
        [["0.165", "0.167586"], ["0.035", "0.0324138"]],
        None,
    );
}

#[test]
fn object_empty_curve_preserves_the_linear_run() {
    compare(
        "object-linear",
        include_bytes!(
            "../../../../../tests/parity/mixed-filament-runtime/parts-object-linear.3mf"
        ),
        [["0.167586"; 2], ["0.0324138"; 2]],
        None,
    );
}

fn compare(
    label: &str,
    project: &[u8],
    [lower_heights, upper_heights]: [[&str; 2]; 2],
    short_part_collapses: Option<bool>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let reference = NativeCase::slice_live(&runner, project, &format!("mixed-part-curve-{label}-"));
    assert!(
        reference
            .native
            .lines()
            .any(|line| line == "; filament: 1,2")
    );
    let early = layer(&reference.native, "0.4");
    assert!(body_tools(early).eq(["T1"]));
    let (lower, upper) = early.split_once("\nT1\n").unwrap();
    for (pass, heights) in [(lower, lower_heights), (upper, upper_heights)] {
        for height in heights {
            assert_eq!(
                wall_islands_at_height(pass, height),
                heights.map(|h| h == height)
            );
        }
    }
    if let Some(collapses) = short_part_collapses {
        let last_short = layer(&reference.native, "3");
        assert!(body_tools(last_short).eq(["T0", "T1"]));
        let (before_t0, lower) = last_short.split_once("\nT0\n").unwrap();
        let height_marker = before_t0
            .lines()
            .rfind(|line| line.starts_with("; LAYER_HEIGHT: "))
            .unwrap();
        let (lower, upper) = lower.split_once("\nT1\n").unwrap();
        let lower = format!("{height_marker}\n{lower}");
        assert_eq!(wall_islands_at_height(&lower, "0.2"), [collapses, false]);
        assert_eq!(
            wall_islands_at_height(&lower, "0.0609184"),
            [!collapses, true]
        );
        assert_eq!(
            wall_islands_at_height(upper, "0.139082"),
            [!collapses, true]
        );
    }
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn layer<'a>(gcode: &'a str, z: &str) -> &'a str {
    let (_, body) = gcode.split_once(&format!("; Z_HEIGHT: {z}\n")).unwrap();
    body.split_once("; CHANGE_LAYER\n").unwrap().0
}
