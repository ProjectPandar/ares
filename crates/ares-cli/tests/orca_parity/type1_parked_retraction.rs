use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, expected: Option<(usize, &str, &str)>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    assert!(case.native.contains("\n; NOZZLE_CHANGE_START "));
    let lengths: Vec<_> = case
        .native
        .lines()
        .filter(|line| line.starts_with("; parked probe next="))
        .map(|line| line.split_once(" length=").unwrap().1)
        .collect();
    if let Some((count, first, later)) = expected {
        assert_eq!(lengths.len(), count);
        assert_eq!(lengths[0], first);
        assert!(lengths[1..].iter().all(|length| *length == later));
    } else {
        assert!(lengths.is_empty());
    }
    case.compare(GenerationMetadata::default());
}

#[test]
fn cross_head_reads_unused_then_parked_incoming_axis() {
    check(
        include_bytes!("../../../../tests/parity/type1-parked-retraction/h2c-cross-value.3mf"),
        "type1-parked-cross-value-",
        Some((33, "0", "2")),
    );
}

#[test]
fn same_head_reads_live_shared_axis_before_selection() {
    check(
        include_bytes!("../../../../tests/parity/type1-parked-retraction/h2c-same-value.3mf"),
        "type1-parked-same-value-",
        Some((25, "2", "2")),
    );
}

#[test]
fn cross_head_saved_template_matches() {
    check(
        include_bytes!("../../../../tests/parity/type1-cross-head-ramming-rate/h2c-control.3mf"),
        "type1-parked-cross-stock-",
        None,
    );
}

#[test]
fn same_head_saved_template_matches() {
    check(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf"),
        "type1-parked-same-stock-",
        None,
    );
}

#[test]
fn cross_head_template_preserves_literal_zero() {
    check(
        include_bytes!("../../../../tests/parity/type1-parked-retraction/h2c-cross-literal.3mf"),
        "type1-parked-cross-literal-",
        Some((33, "0", "0")),
    );
}

#[test]
fn same_head_template_preserves_literal_zero() {
    check(
        include_bytes!("../../../../tests/parity/type1-parked-retraction/h2c-same-literal.3mf"),
        "type1-parked-same-literal-",
        Some((25, "0", "0")),
    );
}
