//! OrcaSlicer.cpp:3851-4023,4168: flush matrix rebuild uses pre-override support flags.
use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;
use ares_core::{ConfigOverrides, GenerationMetadata};

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/nozzle-reader-clearance/left.3mf"
));

#[test]
fn cli_nozzle_volume_type_rebuild_uses_loaded_support_flags() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let area = "0x0,256x0,256x256,0x256#0x0,20x0,20x10,0x10";
    let options = [
        "--nozzle-volume-type",
        "Hybrid,TPU High Flow",
        "--filament-is-support=1,0,0",
        "--extruder-printable-area",
        area,
        "--prime-tower-skip-points=0",
    ];
    let overrides = ConfigOverrides::from_cli_json(
        br#"{"nozzle_volume_type":["Hybrid","TPU High Flow"],"filament_is_support":["1","0","0"],"extruder_printable_area":["0x0,256x0,256x256,0x256","0x0,20x0,20x10,0x10"],"prime_tower_skip_points":"0"}"#,
    )
    .unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        PROJECT,
        "cli-matrix-support-",
        &options,
        overrides,
    );
    assert!(case.native.contains(
        "; flush_volumes_matrix = 0,474,311,303,0,308,444,520,0,0,474,311,303,0,308,444,520,0\n"
    ));
    case.compare(GenerationMetadata::deterministic(2026, 12, 29, 0, 0, 0));
}
