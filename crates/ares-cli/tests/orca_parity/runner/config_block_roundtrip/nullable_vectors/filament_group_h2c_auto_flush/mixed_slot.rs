use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};

use super::{NativeCase, OrcaRunner, maps};
use crate::runner::application;

const CONTROL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-static-flush-mixed-slot/control.3mf"
));
const UNUSED: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-static-flush-mixed-slot/unused-mixed.3mf"
));
const ACTIVE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-static-flush-mixed-slot/active-mixed.3mf"
));
const REFUSAL: &str = "unsupported automatic filament grouping context";

fn native_case(project: &[u8], label: &str) -> NativeCase {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, project, label);
    assert!(
        case.native
            .contains("\n; filament_map_mode = Auto For Flush\n")
    );
    case
}

#[test]
fn no_mixed_slot_matches_native() {
    let case = native_case(CONTROL, "h2c-mixed-control-");
    assert_eq!(maps(&case.native), ["2,1", "0,0", "1,0"]);
    case.compare(GenerationMetadata::default());
}

#[test]
fn unused_mixed_slot_matches_native() {
    let case = native_case(UNUSED, "h2c-mixed-unused-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    case.compare(GenerationMetadata::default());
}

#[test]
fn active_mixed_slot_remains_unsupported() {
    let case = native_case(ACTIVE, "h2c-mixed-active-");
    assert_eq!(maps(&case.native), ["2,1,1", "0,0,0", "1,0,1"]);
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            ACTIVE,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let output = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(
        case.root.join("ares.api.error"),
        format!("{:?}\n", api.as_ref().err()),
    )
    .unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(
        case.root.join("ares.cli.exit"),
        format!("{:?}\n", cli.status.code()),
    )
    .unwrap();
    assert!(matches!(api, Err(SliceError::InvalidInput(message)) if message == REFUSAL));
    assert_eq!(cli.status.code(), Some(1));
    assert!(cli.stdout.is_empty());
    assert_eq!(cli.stderr, format!("Error: {REFUSAL}\n").as_bytes());
    assert!(!output.exists());
}
