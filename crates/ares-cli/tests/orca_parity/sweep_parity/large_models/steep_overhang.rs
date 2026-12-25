use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn classic_steep_overhang_threshold_below_half_width() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "steep-overhang",
        ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
        &[
            ("overhang_reverse", "1"),
            ("overhang_reverse_threshold", "0.1"),
        ],
        "extruder_idler.obj",
    );
}
