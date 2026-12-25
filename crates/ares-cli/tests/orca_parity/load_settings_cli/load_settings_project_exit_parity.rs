//! Planned/generated preset selection on saved projects: machine/process
//! without filaments, selection above the embedded count, machine-switch
//! default-process resolution, and flush-matrix preparation.
#![cfg(target_os = "linux")]

use super::load_settings_project_exit_parity_support::{
    args_for, artifact_root, check, fixture, native_environment, presets, rewrite_project_settings,
};
use super::project_preset_support::run;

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

#[test]
fn selection_above_embedded_filaments_refused() {
    let root = artifact_root("filaments-above-project-");
    let cant = fixture("ordered-slicing-warnings/cantilever-with-gap.3mf");
    let spool = presets("core", "fil", 1);
    let filament = spool.last().unwrap();
    let sparse = format!("{filament};;{filament}");
    for action in ["set", "e3", "slice", "sl3", "upset", "upe3", "up"] {
        let args = args_for(action, &presets("core", "all2", 2));
        let result = run(&root, "ares", &args, &cant);
        assert_eq!(result.0, Some(1), "refusal exit {action}");
        assert!(result.1.is_empty(), "refusal stdout {action}");
        assert_eq!(
            String::from_utf8(result.2).unwrap(),
            "Error: loaded filament selection has 2 slots but the project embeds 1; load at most 1 files or add the filament to the project first\n",
            "refusal stderr {action}"
        );
    }
    let args = vec![
        "--export-settings".to_owned(),
        "s.json".to_owned(),
        "--load-filaments".to_owned(),
        sparse,
    ];
    let result = run(&root, "ares", &args, &cant);
    assert_eq!(result.0, Some(1), "sparse refusal exit");
    assert_eq!(
        String::from_utf8(result.2).unwrap(),
        "Error: loaded filament selection has 2 slots but the project embeds 1; load at most 1 files or add the filament to the project first\n",
        "sparse refusal stderr"
    );
}

#[test]
fn embedded_filament_count_comes_from_project_names() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("loaded-filament-count-");
    let cat = fixture("bbl-type1-tower/two-categories.3mf");
    let cant = fixture("ordered-slicing-warnings/cantilever-with-gap.3mf");
    let missing = rewrite_project_settings(&root, "missing.3mf", &cant, |settings| {
        settings.remove("filament_settings_id");
    });
    check(
        &root,
        (
            "cant-count-missing",
            "set",
            &presets("core", "all", 1),
            &missing,
            true,
        ),
    );
    let short = rewrite_project_settings(&root, "short.3mf", &cat, |settings| {
        if let Some(serde_json::Value::Array(names)) = settings.get_mut("filament_settings_id") {
            names.pop();
        }
    });
    let args = {
        let mut args = vec!["--export-settings".to_owned(), "s.json".to_owned()];
        args.extend(presets("h2d", "all2", 2));
        args
    };
    let result = run(&root, "ares", &args, &short);
    assert_eq!(result.0, Some(1), "short count refusal exit");
    assert!(
        String::from_utf8(result.2)
            .unwrap()
            .contains("loaded filament selection has 2 slots but the project embeds 1"),
        "short count refusal stderr"
    );
}
