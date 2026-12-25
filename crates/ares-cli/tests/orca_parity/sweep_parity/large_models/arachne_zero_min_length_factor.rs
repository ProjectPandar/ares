use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn arachne_zero_min_length_factor_keeps_default() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "arachne-min-length-factor",
        ("Elegoo", "Elegoo Neptune 4 0.4 nozzle"),
        &[("wall_generator", "arachne"), ("min_length_factor", "0")],
        "extruder_idler.obj",
    );
}
