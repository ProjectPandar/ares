use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

use super::{body_tools, layer_heights, wall_islands_at_height};

#[test]
fn whole_object_curve_samples_automatic_tangents() {
    compare(
        "default",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/curve-default.3mf"),
        ["0.157918", "0.0420816"],
    );
}

#[test]
fn whole_object_curve_samples_explicit_outgoing_tangent() {
    compare(
        "explicit",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/curve-explicit.3mf"),
        ["0.159877", "0.0401232"],
    );
}

#[test]
fn empty_curve_matches_the_linear_range() {
    compare(
        "linear",
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/gradient.3mf"),
        ["0.168571", "0.0314286"],
    );
}

fn compare(label: &str, project: &[u8], [lower_height, upper_height]: [&str; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let reference =
        NativeCase::slice_live(&runner, project, &format!("mixed-gradient-curve-{label}-"));
    assert!(
        reference
            .native
            .lines()
            .any(|line| line == "; filament: 1,2")
    );
    let (_, layers) = reference.native.split_once("; CHANGE_LAYER\n").unwrap();
    let (first, remaining) = layers.split_once("; CHANGE_LAYER\n").unwrap();
    assert!(first.contains("; Z_HEIGHT: 0.2\n"));
    assert!(layer_heights(first).eq([0.2]));
    assert!(body_tools(first).next().is_none());
    let (second, _) = remaining.split_once("; CHANGE_LAYER\n").unwrap();
    assert!(second.contains("; Z_HEIGHT: 0.4\n"));
    assert!(body_tools(second).eq(["T1"]));
    let (lower, upper) = second.split_once("\nT1\n").unwrap();
    assert!(wall_islands_at_height(lower, lower_height).contains(&true));
    assert!(wall_islands_at_height(upper, upper_height).contains(&true));
    reference.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
