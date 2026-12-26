use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn vertical_shell_nearby_filter_zero_walls_ensure_all() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "vertical-shell-nearby-zero-walls",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "0"),
            ("ensure_vertical_shell_thickness", "ensure_all"),
            ("enable_support", "1"),
        ],
        "extruder_idler.obj",
    );
}

#[test]
fn vertical_shell_nearby_filter_zero_walls_zero_density() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "vertical-shell-nearby-zero-density",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "0"),
            ("sparse_infill_density", "0%"),
            ("ensure_vertical_shell_thickness", "ensure_all"),
            ("enable_support", "1"),
        ],
        "extruder_idler.obj",
    );
}

#[test]
fn vertical_shell_nearby_filter_two_walls_control() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "vertical-shell-nearby-two-walls-control",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "2"),
            ("ensure_vertical_shell_thickness", "ensure_all"),
            ("enable_support", "1"),
        ],
        "extruder_idler.obj",
    );
}
