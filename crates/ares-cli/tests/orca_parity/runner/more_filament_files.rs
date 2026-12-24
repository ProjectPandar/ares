#![cfg(target_os = "linux")]

use super::OrcaRunner;

#[path = "more_filament_files/fixtures.rs"]
mod fixtures;
use fixtures::{Inputs, check, slice};

#[test]
fn loaded_filament_counts_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(inputs) = Inputs::new() else {
        return;
    };
    let more = inputs.more();
    let equal = inputs.list(&inputs.filaments[..2]);
    let fewer = inputs.filaments[0].display().to_string();
    check(
        &runner,
        &inputs,
        "non-bambu-more-slice0",
        &slice(&inputs.non_bambu, &more),
    );
    let mut s1 = slice(&inputs.non_bambu, &more);
    s1[1] = "1".into();
    check(&runner, &inputs, "non-bambu-more-slice1", &s1);
    check(
        &runner,
        &inputs,
        "non-bambu-equal",
        &slice(&inputs.non_bambu, &equal),
    );
    check(
        &runner,
        &inputs,
        "non-bambu-fewer",
        &slice(&inputs.non_bambu, &fewer),
    );
    check(
        &runner,
        &inputs,
        "bambu-more-tower-slice0",
        &slice(&inputs.bambu, &more),
    );
    let mut b1 = slice(&inputs.bambu, &more);
    b1[1] = "1".into();
    check(&runner, &inputs, "bambu-more-slice1", &b1);
    check(
        &runner,
        &inputs,
        "bambu-equal",
        &slice(&inputs.bambu, &equal),
    );
}

#[test]
fn interior_gap_loaded_filaments_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(inputs) = Inputs::new() else {
        return;
    };
    let gap = inputs.gap();
    check(&runner, &inputs, "gap", &slice(&inputs.non_bambu, &gap));
    let mut default = slice(&inputs.non_bambu, &gap);
    default.insert(4, "--load-defaultfila".into());
    check(&runner, &inputs, "gap-default", &default);
}

#[test]
fn one_used_and_saved_gcode_more_filaments_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(inputs) = Inputs::new() else {
        return;
    };
    let more = inputs.more();
    check(
        &runner,
        &inputs,
        "one-used",
        &slice(&inputs.one_used, &more),
    );
    check(
        &runner,
        &inputs,
        "saved-gcode",
        &slice(&inputs.sliced, &more),
    );
}

#[test]
fn more_filament_export_routes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(inputs) = Inputs::new() else {
        return;
    };
    let more = inputs.more();
    let export_3mf = vec![
        "--export-3mf".into(),
        "out/x.3mf".into(),
        "--load-filaments".into(),
        more.clone(),
        inputs.non_bambu.display().to_string(),
    ];
    check(&runner, &inputs, "non-bambu-export-3mf", &export_3mf);
    for (label, input) in [("non-bambu", &inputs.non_bambu), ("bambu", &inputs.bambu)] {
        let args = vec![
            "--export-settings".into(),
            "out/s.json".into(),
            "--load-filaments".into(),
            more.clone(),
            input.display().to_string(),
        ];
        check(&runner, &inputs, &format!("{label}-export-settings"), &args);
    }
    let plain = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        inputs.creality.clone(),
        "--load-filaments".into(),
        more.clone(),
        inputs.plain.display().to_string(),
    ];
    check(&runner, &inputs, "plain-3mf", &plain);
    let ids = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-filaments".into(),
        more,
        "--load-filament-ids".into(),
        "1".into(),
        inputs.non_bambu.display().to_string(),
    ];
    check(&runner, &inputs, "load-filament-ids", &ids);
}

#[test]
fn added_slot_option_columns_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(inputs) = Inputs::new() else {
        return;
    };
    let prefix = format!(
        "{};{};",
        inputs.filaments[0].display(),
        inputs.filaments[1].display()
    );
    for (label, third) in [
        ("variant", &inputs.variant),
        ("colour", &inputs.colour),
        ("map", &inputs.map),
        ("flush", &inputs.flush),
    ] {
        let args = vec![
            "--export-settings".into(),
            "out/s.json".into(),
            "--load-filaments".into(),
            format!("{prefix}{}", third.display()),
            inputs.bambu.display().to_string(),
        ];
        check(&runner, &inputs, &format!("column-{label}"), &args);
    }
}

#[test]
fn more_filament_files_with_load_settings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(inputs) = Inputs::new() else {
        return;
    };
    let more = inputs.more();
    for (label, input, settings) in [
        ("non-bambu", &inputs.non_bambu, &inputs.creality),
        ("bambu", &inputs.bambu, &inputs.bambu_settings),
    ] {
        let args = vec![
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            "--load-settings".into(),
            settings.clone(),
            "--load-filaments".into(),
            more.clone(),
            input.display().to_string(),
        ];
        check(&runner, &inputs, &format!("load-settings-{label}"), &args);
    }
}
