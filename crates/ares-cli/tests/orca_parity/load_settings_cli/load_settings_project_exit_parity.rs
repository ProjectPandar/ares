//! Planned/generated preset selection on saved projects: machine/process
//! without filaments, selection above the embedded count, machine-switch
//! default-process resolution, and flush-matrix preparation.
#![cfg(target_os = "linux")]

use super::load_settings_project_exit_parity_support::{
    artifact_root, check, fixture, native_environment, presets,
};

#[test]
fn machine_and_process_without_filaments_keep_project() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("presets-without-filaments-");
    let cube2 = fixture("belt-brim-fallback/auto-brim-on-both-plates.3mf");
    for action in ["set", "slice", "e3"] {
        check(
            &root,
            (
                "cube2-mach",
                action,
                &presets("core", "mach", 1),
                &cube2,
                action != "e3",
            ),
        );
        check(
            &root,
            (
                "cube2-mp",
                action,
                &presets("core", "mp", 1),
                &cube2,
                action != "e3",
            ),
        );
    }
    for action in ["set", "slice", "e3"] {
        check(
            &root,
            (
                "cube2-proc-incompat",
                action,
                &presets("core", "proc", 1),
                &cube2,
                false,
            ),
        );
    }
}
