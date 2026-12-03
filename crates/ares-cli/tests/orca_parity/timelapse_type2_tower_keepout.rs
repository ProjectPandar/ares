use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8], label: &str, (x, y): (u16, u16), tower_blocks: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    assert_eq!(
        case.native.matches("\n; CP TOOLCHANGE START\n").count(),
        tower_blocks
    );
    let positions: Vec<_> = case
        .native
        .lines()
        .filter(|line| line.starts_with("; TIMELAPSE_SAFE x="))
        .collect();
    assert_eq!(positions.len(), 50);
    let expected = format!("; TIMELAPSE_SAFE x={x} y={y} ok=true");
    assert!(positions.iter().all(|position| *position == expected));
    case.compare(GenerationMetadata::default());
}

#[test]
fn picker_excludes_the_type2_rectangle() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-type2-tower-keepout/xplorer-near.3mf"),
        "type2-timelapse-xplorer-near-",
        (264, 195),
        2,
    );
}

#[test]
fn picker_uses_the_moved_type2_rectangle_position() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-type2-tower-keepout/xplorer-away.3mf"),
        "type2-timelapse-xplorer-away-",
        (211, 254),
        2,
    );
}

#[test]
fn picker_ignores_the_disabled_type2_rectangle() {
    compare(
        include_bytes!("../../../../tests/parity/timelapse-type2-tower-keepout/xplorer-off.3mf"),
        "type2-timelapse-xplorer-off-",
        (211, 254),
        0,
    );
}

#[test]
fn picker_excludes_the_type2_rib_at_its_rotated_offset() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-type2-tower-keepout/mytoolchanger-near.3mf"
        ),
        "type2-timelapse-mytoolchanger-near-",
        (225, 174),
        2,
    );
}

#[test]
fn picker_uses_the_moved_type2_rib_position() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-type2-tower-keepout/mytoolchanger-away.3mf"
        ),
        "type2-timelapse-mytoolchanger-away-",
        (225, 175),
        2,
    );
}

#[test]
fn picker_ignores_the_disabled_type2_rib() {
    compare(
        include_bytes!(
            "../../../../tests/parity/timelapse-type2-tower-keepout/mytoolchanger-off.3mf"
        ),
        "type2-timelapse-mytoolchanger-off-",
        (225, 175),
        0,
    );
}
