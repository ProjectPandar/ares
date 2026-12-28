#![cfg(target_os = "linux")]

//! Two loaded filaments with one `filament_is_support` value end with 251 while the settings are
//! composed (`OrcaSlicer.cpp:3929-3933`), before an empty plate is found.

use super::{
    OrcaRunner,
    arranged_project_support::{CUBE, argv, compare_plates, work_dir},
};

fn compare(name: &str, filaments: usize, status: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/direct-stl-process-compatibility");
    let preset = |name: &str| fixture.join(name).display().to_string();
    let settings = [preset("machine.json"), preset("process.json")].join(";");
    let filaments = vec![preset("filament.json"); filaments].join(";");
    let args = [
        "--debug",
        "0",
        "--slice",
        "0",
        "--arrange",
        "0",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    let argv = argv(&args, &[&repo.join(CUBE)]);
    compare_plates(&work_dir(name), &argv, &runner, status);
}

#[test]
fn support_count_is_checked_before_the_empty_plate() {
    compare("support-count-two-", 2, 251);
}

#[test]
fn empty_plate_is_found_with_a_matching_support_count() {
    compare("support-count-one-", 1, 206);
}
