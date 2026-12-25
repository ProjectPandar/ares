use super::compare_changed_process;
use crate::runner::OrcaRunner;

#[test]
fn organic_tree_reports_a_potentially_lost_branch() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_changed_process(
        &runner,
        "tree-lost-branch",
        ("Creality", "Creality K1 (0.4 nozzle)"),
        &[
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("tree_support_branch_diameter_angle", "0"),
        ],
        "A_upsidedown.obj",
    );
}
