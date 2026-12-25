use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn classic_inward_wipe_checks_candidate_direction_from_nozzle() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "inward-wipe-direction-classic",
        ("Creality", "Creality Ender-3 V2 0.4 nozzle"),
        &[("wipe_inward", "1"), ("wall_generator", "classic")],
        "frog_legs.obj",
    );
}

#[test]
fn arachne_inward_wipe_checks_candidate_direction_from_nozzle() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "inward-wipe-direction-arachne",
        ("Creality", "Creality Ender-3 V2 0.4 nozzle"),
        &[("wipe_inward", "1"), ("wall_generator", "arachne")],
        "frog_legs.obj",
    );
}
