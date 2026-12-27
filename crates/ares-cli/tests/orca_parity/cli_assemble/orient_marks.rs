use std::fs;

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn check(runner: &OrcaRunner, root: &std::path::Path, args: &[&str]) {
    let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    let native = run_native(runner, &native_dir, args);
    let ares = run_ares(&ares_dir, None, args);
    assert_equal_outputs(root.file_name().unwrap().to_str().unwrap(), &native, &ares);
}

#[test]
fn orient_marks_follow_option_position_and_object_identity() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("orient-marks-")
        .tempdir()
        .unwrap();
    let stl = parity_fixture("cube10.stl");
    let saved = parity_fixture("saved-painted/pshared.3mf");
    let stl_str = stl.display().to_string();
    let saved_str = saved.display().to_string();
    for (label, input) in [("stl", stl_str.as_str()), ("saved", saved_str.as_str())] {
        for (order, flags) in [
            (
                "orient-before-assemble",
                ["--orient", "1", "--assemble", "--info"],
            ),
            (
                "orient-after-assemble",
                ["--assemble", "--orient", "1", "--info"],
            ),
        ] {
            check(
                &runner,
                &tmp.path().join(format!("{label}-{order}")),
                &flags.into_iter().chain([input]).collect::<Vec<_>>(),
            );
        }
    }
    check(
        &runner,
        &tmp.path().join("saved-orient-alone"),
        &["--orient", "1", "--info", saved_str.as_str()],
    );
}
