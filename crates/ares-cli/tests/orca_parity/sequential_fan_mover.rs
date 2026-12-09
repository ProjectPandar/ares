use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn compare(project: &[u8], label: &str, layer_count: usize, marker_counts: [usize; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    let (startup, layers) = case.native.split_once("\n;LAYER_CHANGE\n").unwrap();
    for (span, count) in [startup, layers].into_iter().zip(marker_counts) {
        assert_eq!(
            span.lines()
                .filter(|line| *line == ";_FAN_MOVER_SKIP_START")
                .count(),
            count
        );
        assert_eq!(
            span.lines()
                .filter(|line| *line == ";_FAN_MOVER_SKIP_END")
                .count(),
            count
        );
    }
    assert_eq!(
        case.native.lines().filter(|line| *line == ";Z:0.2").count(),
        layer_count
    );
    assert_eq!(
        case.native
            .lines()
            .filter(|line| *line == "; SEQ_MARKER z=0.2")
            .count(),
        layer_count
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn sequential_toolchange_retains_fan_markers() {
    compare(
        include_bytes!("../../../../tests/parity/sequential-fan-mover/small-seq-default.3mf"),
        "sequential-fan-mover-stock-",
        2,
        [1, 1],
    );
}

#[test]
fn disabled_fan_timing_omits_markers() {
    compare(
        include_bytes!("../../../../tests/parity/sequential-fan-mover/small-seq-default-off.3mf"),
        "sequential-fan-mover-disabled-",
        2,
        [0, 0],
    );
}

#[test]
fn layer_toolchange_consumes_fan_markers() {
    compare(
        include_bytes!("../../../../tests/parity/sequential-fan-mover/small-layer-uniform.3mf"),
        "sequential-fan-mover-by-layer-",
        1,
        [1, 0],
    );
}

#[test]
fn sequential_toolchange_retains_fan_markers_at_full_initial_travel_speed() {
    compare(
        include_bytes!("../../../../tests/parity/sequential-fan-mover/small-seq-uniform.3mf"),
        "sequential-fan-mover-full-speed-",
        2,
        [1, 1],
    );
}
