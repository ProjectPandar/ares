use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[cfg(unix)]
#[path = "timelapse_object_exclusions.rs"]
mod object_exclusions;

fn compare(project: &[u8], label: &str, expected_x: u16, tower_enabled: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    assert_eq!(
        case.native.contains("\n; CP TOOLCHANGE START\n"),
        tower_enabled
    );
    let positions: Vec<_> = case
        .native
        .lines()
        .filter(|line| line.starts_with("; TIMELAPSE_SAFE x="))
        .collect();
    assert_eq!(positions.len(), 16);
    let expected = format!("; TIMELAPSE_SAFE x={expected_x} y=152 ok=true");
    assert!(positions.iter().all(|position| *position == expected));
    case.compare(GenerationMetadata::default());
}

#[test]
fn picker_subtracts_the_type1_tower_footprint() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-tower-keepout/on-back-left.3mf"),
        "timelapse-keepout-back-left-",
        129,
        true,
    );
}

#[test]
fn picker_keeps_the_position_when_the_tower_is_disabled() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-tower-keepout/off-back-left.3mf"),
        "timelapse-keepout-disabled-",
        125,
        false,
    );
}

#[test]
fn picker_uses_the_saved_tower_position() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-tower-keepout/on-left-near.3mf"),
        "timelapse-keepout-moved-",
        125,
        true,
    );
}
