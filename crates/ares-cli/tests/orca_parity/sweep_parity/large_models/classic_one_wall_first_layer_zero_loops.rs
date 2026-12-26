use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn classic_only_one_wall_first_layer_with_zero_wall_loops() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "classic-one-wall-first-layer-zero-loops",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "0"),
            ("only_one_wall_first_layer", "1"),
        ],
        "cube_with_hole.obj",
    );
}

#[test]
fn classic_only_one_wall_first_layer_zero_loops_without_bottom_shell() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "classic-one-wall-first-layer-no-bottom",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "0"),
            ("only_one_wall_first_layer", "1"),
            ("bottom_shell_layers", "0"),
        ],
        "cube_with_hole.obj",
    );
}

#[test]
fn classic_only_one_wall_first_layer_with_two_wall_loops() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "classic-one-wall-first-layer-two-loops",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "2"),
            ("only_one_wall_first_layer", "1"),
        ],
        "cube_with_hole.obj",
    );
}
