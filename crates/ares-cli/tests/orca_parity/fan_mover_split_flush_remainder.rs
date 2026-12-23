use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[path = "fan_mover_axis_role.rs"]
mod fan_mover_axis_role;
#[path = "fan_mover_reader.rs"]
mod fan_mover_reader;

fn compare(project: &[u8], label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    case.compare(GenerationMetadata::default());
}

#[test]
fn split_move_uses_export_precision() {
    compare(
        include_bytes!(
            "../../../../tests/parity/fan-mover-split-flush-remainder/split-high-precision.3mf"
        ),
        "fan-mover-split-flush-remainder-split-high-precision-",
    );
}

#[test]
fn middle_insertion_does_not_split_rapid_move() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-split-flush-remainder/g0-kickstart.3mf"),
        "fan-mover-split-flush-remainder-g0-kickstart-",
    );
}

#[test]
fn tool_change_keeps_buffer_order() {
    compare(
        include_bytes!("../../../../tests/parity/fan-mover-split-flush-remainder/t-flush.3mf"),
        "fan-mover-split-flush-remainder-t-flush-",
    );
}
