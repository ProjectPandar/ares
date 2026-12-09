use super::{NativeCase, OrcaRunner, maps};

const CONTROL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-auto-flush-hybrid/control.3mf"
));
const MIXED: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-auto-flush-hybrid/right-3-3.3mf"
));
const HIGH_FLOW_ONLY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-auto-flush-hybrid/right-0-3.3mf"
));
const ALTERNATE_MAXIMA: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-auto-flush-hybrid/alternate-maxima.3mf"
));
const LEFT_HYBRID: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-auto-flush-hybrid/left-hybrid.3mf"
));

#[test]
fn hybrid_gui_standard_control_matches_native() {
    compare(
        "control",
        CONTROL,
        ("1,6", "Standard#1;Standard#6"),
        ["2", "0", "1"],
        "25",
    );
}

#[test]
fn hybrid_gui_mixed_inventory_matches_native() {
    compare(
        "mixed",
        MIXED,
        (
            "1,6",
            "Standard#1;\"Standard#3|High Flow#3|E3D High Flow#0\"",
        ),
        ["2", "0", "1"],
        "25",
    );
}

#[test]
fn hybrid_gui_high_flow_only_matches_native() {
    compare(
        "high-flow-only",
        HIGH_FLOW_ONLY,
        (
            "1,6",
            "Standard#1;\"Standard#0|High Flow#3|E3D High Flow#0\"",
        ),
        ["2", "1", "1"],
        "40",
    );
}

#[test]
fn hybrid_archive_alternate_maxima_matches_native() {
    compare(
        "alternate-maxima",
        ALTERNATE_MAXIMA,
        (
            "1,4",
            "Standard#1;\"Standard#0|High Flow#3|E3D High Flow#0\"",
        ),
        ["2", "1", "1"],
        "40",
    );
}

#[test]
fn hybrid_archive_left_head_matches_native() {
    compare(
        "left-head",
        LEFT_HYBRID,
        (
            "3,4",
            "\"Standard#0|High Flow#3|E3D High Flow#0\";Standard#0",
        ),
        ["1", "1", "1"],
        "40",
    );
}

fn compare(
    label: &str,
    input: &[u8],
    (maxima, inventory): (&str, &str),
    assignment: [&str; 3],
    max_flow: &str,
) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, input, &format!("h2c-auto-hybrid-{label}-"));
    assert!(
        case.native
            .contains(&format!("\n; extruder_max_nozzle_count = {maxima}\n"))
    );
    assert!(
        case.native
            .contains(&format!("\n; extruder_nozzle_stats = {inventory}\n"))
    );
    assert!(
        case.native
            .contains(&format!("\n; filament_max_volumetric_speed = {max_flow}\n"))
    );
    assert_eq!(maps(&case.native), assignment);
    case.compare(ares_core::GenerationMetadata::default());
}
