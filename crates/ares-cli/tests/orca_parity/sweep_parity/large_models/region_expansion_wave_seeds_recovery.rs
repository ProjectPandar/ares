use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn wave_seeds_vertex_coincident_recovery_zero_walls_ensure_all() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "wave-seeds-recovery-zero-walls-all",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "0"),
            ("layer_height", "0.28"),
            ("ensure_vertical_shell_thickness", "ensure_all"),
            ("enable_support", "1"),
        ],
        "extruder_idler.obj",
    );
}

#[test]
fn wave_seeds_vertex_coincident_recovery_zero_walls_critical() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "wave-seeds-recovery-zero-walls-crit",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("wall_generator", "classic"),
            ("wall_loops", "0"),
            ("ensure_vertical_shell_thickness", "ensure_critical_only"),
            ("enable_support", "1"),
        ],
        "extruder_idler.obj",
    );
}

#[test]
fn wave_seeds_ensure_all_with_walls_control() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "wave-seeds-ensure-all-two-walls",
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
