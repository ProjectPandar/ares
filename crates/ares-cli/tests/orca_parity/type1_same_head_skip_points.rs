use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str, same_head: bool, avoids_perimeter: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    let (nozzles, probe_move, first_return) = if same_head {
        (
            "ON1 NN2",
            "G1 X40 Y190 Z1.2 F12000",
            "G1 X207.427 Y227.794 F60000",
        )
    } else if avoids_perimeter {
        (
            "ON0 NN1",
            "G1 X40 Y190 Z1.1 F12000",
            "G1 X202.3 Y225.904 F60000",
        )
    } else {
        (
            "ON0 NN1",
            "G1 X40 Y190 Z1.1 F12000",
            "G1 X207.333 Y225.904 F60000",
        )
    };
    let marker = format!("\n; NOZZLE_CHANGE_END OF0 NF1 {nozzles}\n");
    let (_, change) = case.native.split_once(&marker).unwrap();
    let (change, _) = change.split_once("\n; CP_TOOLCHANGE_WIPE ").unwrap();
    let probe = format!(
        "\n; probe avoid={}\n{probe_move}\n",
        u8::from(avoids_perimeter)
    );
    let (_, return_moves) = change.split_once(&probe).unwrap();
    let (before_start, after_start) = return_moves
        .split_once("\n; filament start gcode\n")
        .unwrap();
    let approach = if avoids_perimeter {
        before_start
    } else {
        after_start
    };
    assert!(approach.lines().any(|line| line == first_return));
    case.compare(GenerationMetadata::default());
}

#[test]
fn same_head_skip_points_on_returns_directly() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-same-head-skip-points/h2c-same-head-skip-on.3mf"
        ),
        "type1-same-head-skip-on-",
        true,
        false,
    );
}

#[test]
fn same_head_skip_points_off_returns_directly() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-same-head-skip-points/h2c-same-head-skip-off.3mf"
        ),
        "type1-same-head-skip-off-",
        true,
        false,
    );
}

#[test]
fn cross_head_skip_points_on_uses_routed_return() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-same-head-skip-points/h2c-cross-head-skip-on.3mf"
        ),
        "type1-cross-head-skip-on-",
        false,
        true,
    );
}

#[test]
fn cross_head_skip_points_off_returns_directly() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-same-head-skip-points/h2c-cross-head-skip-off.3mf"
        ),
        "type1-cross-head-skip-off-",
        false,
        false,
    );
}
