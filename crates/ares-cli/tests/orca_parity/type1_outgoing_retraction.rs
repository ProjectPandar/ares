use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, tower: bool, inspect_native: impl FnOnce(&[&str])) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    assert_eq!(case.native.contains("\n; NOZZLE_CHANGE_START "), tower);
    let lengths: Vec<_> = case
        .native
        .lines()
        .filter_map(|line| line.strip_prefix("M620.11 O1 T"))
        .collect();
    inspect_native(&lengths);
    case.compare(GenerationMetadata::default());
}

fn assert_outgoing_lengths(lengths: &[&str]) {
    assert!(lengths.len() >= 2);
    let expected = ["8", "13"].into_iter().cycle().take(lengths.len());
    assert!(lengths.iter().copied().eq(expected));
}

#[test]
fn reads_the_outgoing_filament_when_switching_heads() {
    check(
        include_bytes!("../../../../tests/parity/type1-outgoing-retraction/h2c-cross-head.3mf"),
        "type1-outgoing-cross-head-",
        true,
        assert_outgoing_lengths,
    );
}

#[test]
fn reads_the_outgoing_filament_when_switching_nozzles_on_one_head() {
    check(
        include_bytes!("../../../../tests/parity/type1-outgoing-retraction/h2c-same-head.3mf"),
        "type1-outgoing-same-head-",
        true,
        assert_outgoing_lengths,
    );
}

#[test]
fn equal_nozzle_change_retractions_render_the_same_value_in_both_directions() {
    check(
        include_bytes!("../../../../tests/parity/type1-outgoing-retraction/h2c-equal.3mf"),
        "type1-outgoing-equal-",
        true,
        |lengths| {
            assert!(lengths.len() >= 2);
            assert!(lengths.iter().all(|length| *length == "8"));
        },
    );
}

#[test]
fn saved_change_template_without_a_nozzle_retraction_read_matches() {
    check(
        include_bytes!("../../../../tests/parity/type1-outgoing-retraction/h2c-no-read.3mf"),
        "type1-outgoing-no-read-",
        true,
        |lengths| assert!(lengths.is_empty()),
    );
}

#[test]
fn outgoing_filament_binding_also_holds_without_a_tower() {
    check(
        include_bytes!("../../../../tests/parity/non-tower-retraction/h2c-outgoing.3mf"),
        "type1-outgoing-non-tower-",
        false,
        assert_outgoing_lengths,
    );
}
