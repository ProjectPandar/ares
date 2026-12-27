use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn by_object_painted_state_above_filament_count_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, project) in [
        (
            "pshared",
            &include_bytes!(
                "../../../../tests/parity/by-object-painted-extruders/pshared-by-object.3mf"
            )[..],
        ),
        (
            "clone-painted",
            &include_bytes!(
                "../../../../tests/parity/by-object-painted-extruders/clone-painted-by-object.3mf"
            )[..],
        ),
        (
            "range-extruder",
            &include_bytes!(
                "../../../../tests/parity/by-object-painted-extruders/x1c-range-extruder-3-of-2-by-object.3mf"
            )[..],
        ),
    ] {
        let case = NativeCase::slice(&runner, project, &format!("by-object-painted-{label}-"));
        case.compare(GenerationMetadata::default());
    }
}

#[test]
fn by_layer_painted_projects_keep_native_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, project) in [
        (
            "pshared",
            &include_bytes!("../../../../tests/parity/saved-painted/pshared.3mf")[..],
        ),
        (
            "clone-painted",
            &include_bytes!("../../../../tests/parity/planar-cut/clone-painted.3mf")[..],
        ),
        (
            "range-extruder",
            &include_bytes!(
                "../../../../tests/parity/height-range-extruder-above-count/x1c-range-extruder-3-of-2.3mf"
            )[..],
        ),
    ] {
        let case = NativeCase::slice(&runner, project, &format!("by-layer-painted-{label}-"));
        case.compare(GenerationMetadata::default());
    }
}
