#![cfg(target_os = "linux")]

//! `TimelapsePosPicker.cpp:397` / `ExPolygon.cpp:115-125`: a centre on a hole edge
//! is inside the safe area and is kept as the time-lapse position.

use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn timelapse_picker_keeps_centre_on_hole_edge() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project =
        include_bytes!("../../../../tests/parity/timelapse-object-exclusions/hole-edge-centre.3mf");
    let case = NativeCase::slice_live(&runner, project, "timelapse-hole-edge-");
    assert!(
        case.native
            .lines()
            .any(|line| line == "TIMELAPSE_POS x=76 y=118 safe=true"),
        "Native did not pick the centre on the hole edge"
    );
    case.compare(GenerationMetadata::default());
}
