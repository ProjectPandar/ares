//! FillRectilinear.cpp:2796-2801 (v2.5.5): solid infill preserves the original
//! flow spacing when the adjusted integer spacing does not change. The observable
//! witness is the width tag and extrusion amount on solid infill paths.
use crate::{
    OrcaRunner,
    runner::native_api_cli::{NativeCase, sha},
};

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/modifier-feature-filament/control.3mf");

fn observable(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|line| {
            !line.starts_with(';')
                || line.starts_with("; LINE_WIDTH:")
                || line.starts_with(";WIDTH:")
        })
        .collect()
}

#[test]
fn solid_infill_preserves_flow_when_spacing_is_unchanged() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(
        sha(PROJECT),
        "68e5b1010eb40d8ec44b55b349eea04d6088ea6b49212e51402a6f2ea171b652"
    );
    let case = NativeCase::slice(&runner, PROJECT, "solid-infill-flow-spacing-");
    let api = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate_validated(
            PROJECT,
            ares_core::GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("API failed at {:?}: {error}", case.root));
    let expected = observable(&case.native);
    let actual = observable(std::str::from_utf8(&api).unwrap());
    assert_eq!(
        actual, expected,
        "solid infill observable stream at {:?}",
        case.root
    );
}
