#![cfg(target_os = "linux")]

//! `is_smooth_timelapse` needs `--enable-timelapse` (`OrcaSlicer.cpp:4303-4306`), so without it a
//! smooth `timelapse_type` reserves no prime tower in the CLI arrange and plate recentring
//! (spec: docs/architecture/cli-arrange-smooth-timelapse.md).

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{
    OrcaRunner,
    arranged_project_support::{
        CUBE, TwoCubes, argv, compare_export_3mf, compare_export_stl, work_dir,
    },
    sweep_cli_support::compare_cli,
};

const FLAG: &str = "--enable-timelapse";

/// One filament, so only a smooth timelapse needs the prime tower in the middle of the bed.
fn neptune(plain: bool) -> TwoCubes<'static> {
    TwoCubes {
        source: "non-bbl.3mf",
        plain,
        one_filament: true,
        settings: json!({
            "enable_prime_tower": "1",
            "timelapse_type": "1",
            "wipe_tower_x": ["90"],
            "wipe_tower_y": ["90"],
        }),
        two_plates: false,
    }
}

/// The X1C project saved with another `bed_exclude_area` than the system preset has.
fn changed_exclusion(two_plates: bool) -> TwoCubes<'static> {
    TwoCubes {
        source: "two-object.3mf",
        plain: false,
        one_filament: true,
        settings: json!({"enable_prime_tower": "1", "bed_exclude_area": ["0x0"]}),
        two_plates,
    }
}

fn run_case(
    name: &str,
    project: &TwoCubes<'_>,
    args: &[&str],
    compare: fn(&Path, &[OsString], &OrcaRunner),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_dir(name);
    let input = root.join("project.3mf");
    project.write(&input);
    compare(&root, &argv(args, &[&input]), &runner);
}

#[test]
fn saved_project_global_arrange_without_flag_reserves_no_tower() {
    let args = ["--slice", "0", "--arrange", "1"];
    run_case("smooth-global-", &neptune(false), &args, compare_cli);
}

#[test]
fn saved_project_global_arrange_with_flag_reserves_the_tower() {
    let args = ["--slice", "0", "--arrange", "1", FLAG];
    run_case("smooth-global-flag-", &neptune(false), &args, compare_cli);
}

#[test]
fn saved_project_plate_arrange_without_flag_reserves_no_tower() {
    let args = ["--slice", "1", "--arrange", "1"];
    run_case("smooth-plate-", &neptune(false), &args, compare_cli);
}

#[test]
fn saved_project_plate_arrange_with_flag_reserves_the_tower() {
    let args = ["--slice", "1", "--arrange", "1", FLAG];
    run_case("smooth-plate-flag-", &neptune(false), &args, compare_cli);
}

#[test]
fn plain_project_arrange_without_flag_reserves_no_tower() {
    let args = ["--slice", "0", "--arrange", "1"];
    run_case("smooth-plain-", &neptune(true), &args, compare_cli);
}

#[test]
fn plain_project_arrange_with_flag_reserves_the_tower() {
    let args = ["--slice", "0", "--arrange", "1", FLAG];
    run_case("smooth-plain-flag-", &neptune(true), &args, compare_cli);
}

#[test]
fn exported_3mf_arrange_without_flag_reserves_no_tower() {
    let args = ["--arrange", "1", "--export-3mf", "arranged.3mf"];
    for (name, plain) in [("smooth-3mf-", false), ("smooth-3mf-plain-", true)] {
        run_case(name, &neptune(plain), &args, compare_export_3mf);
    }
}

#[test]
fn exported_stl_arrange_without_flag_reserves_no_tower() {
    let args = ["--arrange", "1", "--export-stl"];
    for (name, plain) in [("smooth-stl-", false), ("smooth-stl-plain-", true)] {
        run_case(name, &neptune(plain), &args, compare_export_stl);
    }
}

#[test]
fn refreshed_project_arrange_follows_the_flag() {
    let project = changed_exclusion(false);
    let args = [
        "--uptodate",
        "--slice",
        "0",
        "--arrange",
        "1",
        "--timelapse-type=1",
    ];
    run_case("smooth-refresh-", &project, &args, compare_cli);
    let args = [&args[..], &[FLAG]].concat();
    run_case("smooth-refresh-flag-", &project, &args, compare_cli);
}

#[test]
fn refreshed_plate_arrange_follows_the_flag() {
    let project = changed_exclusion(false);
    let args = [
        "--uptodate",
        "--slice",
        "1",
        "--arrange",
        "1",
        "--timelapse-type=1",
    ];
    run_case("smooth-refresh-plate-", &project, &args, compare_cli);
    let args = [&args[..], &[FLAG]].concat();
    run_case("smooth-refresh-plate-flag-", &project, &args, compare_cli);
}

#[test]
fn refreshed_project_recentre_follows_the_flag() {
    let project = changed_exclusion(false);
    let args = ["--uptodate", "--slice", "1", "--timelapse-type=1"];
    run_case("smooth-recentre-", &project, &args, compare_cli);
    let args = [&args[..], &[FLAG]].concat();
    run_case("smooth-recentre-flag-", &project, &args, compare_cli);
}

#[test]
fn refreshed_selected_plate_recentre_follows_the_flag() {
    let project = changed_exclusion(true);
    let args = ["--uptodate", "--slice", "1", "--timelapse-type=1"];
    run_case("smooth-selected-", &project, &args, compare_cli);
    let args = [&args[..], &[FLAG]].concat();
    run_case("smooth-selected-flag-", &project, &args, compare_cli);
}

#[test]
fn refreshed_all_plates_recentre_follows_the_flag() {
    let project = changed_exclusion(true);
    let args = ["--uptodate", "--slice", "0", "--timelapse-type=1"];
    run_case("smooth-all-plates-", &project, &args, compare_cli);
    let args = [&args[..], &[FLAG]].concat();
    run_case("smooth-all-plates-flag-", &project, &args, compare_cli);
}

/// The tower list gains an entry for the plate that is not sliced.
#[test]
fn refreshed_selected_plate_recentre_without_tower_matches_native() {
    let args = ["--uptodate", "--slice", "1"];
    run_case(
        "selected-plain-",
        &changed_exclusion(true),
        &args,
        compare_cli,
    );
}

/// The selected plate's bounds include a tower that two filaments need.
#[test]
fn refreshed_selected_plate_recentre_includes_a_filament_tower() {
    let args = [
        "--uptodate",
        "--slice",
        "1",
        "--enable-support=1",
        "--support-filament=2",
    ];
    run_case(
        "selected-support-",
        &changed_exclusion(true),
        &args,
        compare_cli,
    );
}

/// Loaded presets whose process prints everything with the first filament.
fn loaded_presets(root: &Path) -> [String; 2] {
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/stl-loaded-filament-ids-tower");
    let mut process: Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    for (key, value) in [
        ("timelapse_type", json!("1")),
        ("enable_support", json!("0")),
        ("outer_wall_filament_id", json!("1")),
        ("wipe_tower_x", json!(["115"])),
        ("wipe_tower_y", json!(["115"])),
        // The rib wall prints no cone.
        ("wipe_tower_cone_angle", json!("0")),
    ] {
        process[key] = value;
    }
    let path = root.join("process.json");
    fs::write(&path, serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    let machine = repo.join(
        "OrcaSlicer/resources/profiles/Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json",
    );
    let filament = |name: &str| fixture.join(name).display().to_string();
    [
        format!("{};{}", machine.display(), path.display()),
        format!(
            "{};{}",
            filament("filament_1.json"),
            filament("filament_2.json")
        ),
    ]
}

#[test]
fn stl_and_project_list_arrange_follows_the_flag() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, flag) in [("smooth-list-", None), ("smooth-list-flag-", Some(FLAG))] {
        let root = work_dir(name);
        let input = root.join("project.3mf");
        neptune(true).write(&input);
        let [settings, filaments] = loaded_presets(&root);
        let args: Vec<_> = ["--slice", "0", "--arrange", "1", "--load-settings"]
            .into_iter()
            .chain([settings.as_str(), "--load-filaments", filaments.as_str()])
            .chain(flag)
            .collect();
        let cube = super::repo_root().join(CUBE);
        compare_cli(&root, &argv(&args, &[&cube, &input]), &runner);
    }
}
