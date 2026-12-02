use super::super::super::native_api_cli::NativeCase;
use crate::OrcaRunner;

const DIFFERENT_TOOL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/incoming-tool.3mf"
));
const SAME_TOOL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/shared-tool.3mf"
));

#[test]
fn h2c_sequential_priming_selects_the_incoming_tool_before_origin_travel() {
    compare("h2c-incoming-tool-", DIFFERENT_TOOL, true);
}

#[test]
fn h2c_sequential_priming_retains_the_shared_tool_at_the_boundary() {
    compare("h2c-shared-tool-", SAME_TOOL, false);
}

fn compare(prefix: &str, project: &[u8], changes_tool: bool) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice(&runner, project, prefix);
    let (_, next) = case
        .native
        .rsplit_once("; stop printing object cube-1.stl")
        .unwrap();
    let (boundary, _) = next.split_once("; printing object cube-2.stl").unwrap();
    let (before_travel, after_travel) = boundary
        .split_once("; move to origin position for next object")
        .unwrap();
    let selects_incoming = |line: &str| line.split_ascii_whitespace().next() == Some("T1");
    let selections = before_travel.lines().filter(|line| selects_incoming(line));
    assert_eq!(selections.count(), usize::from(changes_tool));
    assert!(!after_travel.lines().any(selects_incoming));
    if changes_tool {
        assert!(
            before_travel
                .split_once("\nT1\n")
                .unwrap()
                .1
                .contains("; filament start gcode")
        );
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 11, 10, 2, 0, 0,
    ));
}
