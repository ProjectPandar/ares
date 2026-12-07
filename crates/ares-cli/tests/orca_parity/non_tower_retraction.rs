use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PARKED: &str = "M620.10 R";
const NOZZLE_CHANGE: &str = "M620.11 O1 T";

fn check(project: &[u8], name: &str, tower: bool, inspect_native: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    assert_eq!(case.native.contains("\n; WIPE_TOWER_START\n"), tower);
    inspect_native(&case.native);
    case.compare(GenerationMetadata::default());
}

fn values<'a>(gcode: &'a str, command: &str) -> Vec<&'a str> {
    gcode
        .lines()
        .filter_map(|line| line.strip_prefix(command))
        .collect()
}

#[test]
fn stock_template_reads_incoming_retraction_without_a_tower() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2d-stock.3mf"),
        "non-tower-retraction-stock-",
        false,
        |gcode| assert_eq!(values(gcode, PARKED), ["0"]),
    );
}

#[test]
fn returning_to_an_inactive_head_reads_its_parked_retraction() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2d-return.3mf"),
        "non-tower-retraction-return-",
        false,
        |gcode| {
            let lengths = values(gcode, PARKED);
            assert_eq!(lengths.get(..2), Some(["0", "2"].as_slice()));
            assert!(lengths[1..].iter().all(|length| *length == "2"));
        },
    );
}

#[test]
fn nozzle_change_retraction_follows_the_outgoing_filament() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2c-outgoing.3mf"),
        "non-tower-retraction-outgoing-",
        false,
        |gcode| {
            let lengths = values(gcode, NOZZLE_CHANGE);
            assert!(lengths.len() >= 2);
            let expected = ["8", "13"].into_iter().cycle().take(lengths.len());
            assert!(lengths.into_iter().eq(expected));
        },
    );
}

#[test]
fn template_without_a_retraction_read_preserves_non_tower_output() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2d-no-read.3mf"),
        "non-tower-retraction-no-read-",
        false,
        |gcode| assert!(values(gcode, PARKED).is_empty()),
    );
}

#[test]
fn single_filament_does_not_run_the_stock_change_template() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2d-single.3mf"),
        "non-tower-retraction-single-",
        false,
        |gcode| assert!(values(gcode, PARKED).is_empty()),
    );
}

#[test]
fn stock_template_still_reads_incoming_retraction_on_the_type1_tower() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2d-tower.3mf"),
        "non-tower-retraction-tower-",
        true,
        |gcode| assert_eq!(values(gcode, PARKED), ["0"]),
    );
}
