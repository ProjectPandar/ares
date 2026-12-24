//! Planned/generated preset selection on saved projects: machine/process
//! without filaments, selection above the embedded count, machine-switch
//! default-process resolution, and flush-matrix preparation.
#![cfg(target_os = "linux")]

use std::path::Path;

use super::load_settings_project_exit_parity_support::{
    args_for, artifact_root, check, fixture, native_environment, presets, rewrite_project_settings,
};
use super::project_preset_support::{compare_settings_json, run};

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

#[test]
fn empty_layer_warning_rejects_saved_slice_export() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("empty-layer-warning-");
    let cant = fixture("ordered-slicing-warnings/cantilever-with-gap.3mf");
    check(
        &root,
        (
            "cant-warning-mach",
            "sl3",
            &presets("core", "mach", 1),
            &cant,
            false,
        ),
    );
    check(
        &root,
        (
            "cant-warning-fil",
            "sl3",
            &presets("h2d", "fil", 1),
            &cant,
            false,
        ),
    );
}

#[test]
fn machine_switch_process_full_lookup_matches_native() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("switch-default-process-");
    let cat = fixture("bbl-type1-tower/two-categories.3mf");
    let h2c = fixture("bbl-type1-tower/h2c-0.6-two-heads.3mf");
    for (name, input, prefix) in [
        ("cat-core", &cat, "core"),
        ("cat-h2d", &cat, "h2d"),
        ("h2c-h2d", &h2c, "h2d"),
    ] {
        for action in ["set", "e3", "slice"] {
            check(
                &root,
                (name, action, &presets(prefix, "mach", 1), input, false),
            );
        }
    }
}

#[test]
fn machine_switch_missing_file_result_keeps_upward_list() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("switch-upward-list-");
    let cat = fixture("bbl-type1-tower/two-categories.3mf");
    let ucat = crate::load_settings_cli::project_preset_support::unmarked_project(
        &root,
        "u-cat.3mf",
        &cat,
    );
    for (name, prefix, action, input) in [
        ("cat-h2d-mach", "h2d", "upset", &cat),
        ("cat-core-mach", "core", "upe3", &cat),
        ("cat-en-mach", "en", "e3", &cat),
        ("u-cat-h2d-mach-slice", "h2d", "sl3", &ucat),
        ("u-cat-h2d-mach-e3", "h2d", "upe3", &ucat),
    ] {
        check(
            &root,
            (name, action, &presets(prefix, "mach", 1), input, false),
        );
    }
}

#[test]
fn flush_matrix_rebuild_matches_native_with_loaded_settings() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("flush-rebuild-");
    let two = fixture("interface-shells/two-region-prism.3mf");
    let cat = fixture("bbl-type1-tower/two-categories.3mf");
    check(
        &root,
        ("cat-h2d-all", "set", &presets("h2d", "all", 1), &cat, true),
    );
    check(
        &root,
        ("cat-h2d-mp", "set", &presets("h2d", "mp", 1), &cat, true),
    );
    check(
        &root,
        ("res0-h2d-mp", "set", &presets("h2d", "mp", 1), &two, true),
    );
    check(
        &root,
        (
            "cat-h2d-all",
            "slice",
            &presets("h2d", "all", 1),
            &cat,
            true,
        ),
    );
    check(
        &root,
        ("res0-h2d-mp", "up", &presets("h2d", "mp", 1), &two, true),
    );
}

#[test]
fn project_variant_short_values_follow_native_resize() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("filament-variant-defaults-");
    let cat = fixture("bbl-type1-tower/two-categories.3mf");
    let short = rewrite_project_settings(&root, "short-variant.3mf", &cat, |settings| {
        settings.insert(
            "filament_max_volumetric_speed".to_owned(),
            serde_json::json!(["21"]),
        );
    });
    let mut filament: serde_json::Value = serde_json::from_slice(
        &std::fs::read(fixture("direct-stl-process-compatibility/filament.json")).unwrap(),
    )
    .unwrap();
    filament
        .as_object_mut()
        .unwrap()
        .remove("filament_max_volumetric_speed");
    let filament_path = root.join("no-variant-key.json");
    std::fs::write(&filament_path, serde_json::to_vec(&filament).unwrap()).unwrap();
    let filament = filament_path.display().to_string();
    let args = vec![
        "--export-settings".to_owned(),
        "s.json".to_owned(),
        "--load-filaments".to_owned(),
        filament,
    ];
    let native = run(&root, "native", &args, &short);
    let ares = run(&root, "ares", &args, &short);
    let label = format!("{root:?} variant-short-missing-load");
    assert_eq!(ares.0, native.0, "exit {label}");
    assert_eq!(ares.1, native.1, "stdout {label}");
    assert_eq!(ares.2, native.2, "stderr {label}");
    compare_settings_json(
        Path::new(&label),
        &native.3.join("s.json"),
        &ares.3.join("s.json"),
    );
}
