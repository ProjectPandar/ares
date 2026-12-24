//! Unsliced and multi-input `--export-3mf` route contracts against Native.
use std::fs;
use std::path::Path;

use super::super::OrcaRunner;
use super::plain_multi_support::{
    embedded_plain, export, matches_native, matches_native_fixture, plain, plain_b, presets,
    saved_base, saved_without_volumes,
};
use crate::runner::repo_root;
#[test]
fn unsliced_multi_stl_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let second = fs::read(repo_root().join("tests/parity/stl-export-orient/fresh.stl")).unwrap();
    matches_native(
        root,
        &runner,
        "multi-stl",
        &[],
        &[("a.stl", &first), ("b.stl", &second)],
    );
}

#[test]
fn sliced_selector_multi_stl_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    matches_native(
        root,
        &runner,
        "slice2-multi-stl",
        &["--slice", "2"],
        &[("a.stl", &first), ("a-copy.stl", &first)],
    );
}

#[test]
fn unsliced_multi_plain_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = plain();
    let second = plain_b();
    matches_native_fixture(
        root,
        "arrange-multi-plain",
        &["--arrange", "1"],
        &[("a.3mf", &first), ("b.3mf", &second)],
        "arrange-multi-plain",
    );
}

#[test]
fn unsliced_multi_plain_orient_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let first = plain();
    let second = plain_b();
    matches_native_fixture(
        root,
        "orient-multi-plain",
        &["--orient", "1"],
        &[("a.3mf", &first), ("b.3mf", &second)],
        "orient-multi-plain",
    );
}

#[test]
fn unsliced_saved_without_volumes_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = saved_without_volumes(&runner, root);
    matches_native(
        root,
        &runner,
        "saved-no-volumes",
        &[],
        &[("saved.3mf", &saved)],
    );
    matches_native(
        root,
        &runner,
        "saved-no-volumes-arrange",
        &["--arrange", "1"],
        &[("saved.3mf", &saved)],
    );
}

#[test]
fn unsliced_saved_without_volumes_orient_is_a_typed_refusal_for_the_native_crash() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = saved_without_volumes(&runner, root);
    let files: &[(&str, &[u8])] = &[("saved.3mf", &saved)];
    let argv = ["--orient", "1", "--export-3mf", "out.3mf", "saved.3mf"];
    let (native, native_dir) = export(
        &root.join("orient-no-volumes"),
        "native",
        runner.bin(),
        &argv,
        files,
    );
    assert!(
        native.status.code().is_none(),
        "Native did not crash: {:?}",
        native.status
    );
    assert!(!native_dir.join("out.3mf").exists());
    let (ares, ares_dir) = export(
        &root.join("orient-no-volumes"),
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(
        ares.status.code(),
        Some(254),
        "{}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert!(
        String::from_utf8_lossy(&ares.stderr).contains("unsupported 3MF export option --orient")
    );
    assert!(!ares_dir.join("out.3mf").exists());
}

#[test]
fn unsliced_plain_partial_settings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let input = plain();
    let combined = format!("{settings};{filament}");
    let reversed = {
        let mut parts = settings.split(';').collect::<Vec<_>>();
        parts.reverse();
        format!("{};{}", parts[0], parts[1])
    };
    let filament_in_settings = format!("{};{}", settings.split(';').next().unwrap(), filament);
    for (case, args) in [
        (
            "machine-only",
            vec!["--load-settings", settings.split(';').next().unwrap()],
        ),
        ("machine-process", vec!["--load-settings", &settings]),
        (
            "three-settings",
            vec!["--load-settings", &combined, "--load-filaments", &filament],
        ),
        (
            "filament-in-settings",
            vec![
                "--load-settings",
                &filament_in_settings,
                "--load-filaments",
                &filament,
            ],
        ),
        (
            "reversed",
            vec!["--load-settings", &reversed, "--load-filaments", &filament],
        ),
    ] {
        matches_native(root, &runner, case, &args, &[("plain.3mf", &input)]);
    }
}

#[test]
fn unsliced_plain_duplicate_machine_matches_native_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let machine = settings.split(';').next().unwrap();
    let duplicate = format!("{machine};{machine}");
    let input = plain();
    let files: &[(&str, &[u8])] = &[("plain.3mf", &input)];
    let argv = [
        "--load-settings",
        &duplicate,
        "--load-filaments",
        &filament,
        "--export-3mf",
        "out.3mf",
        "plain.3mf",
    ];
    let (native, _) = export(
        &root.join("dup-machine"),
        "native",
        runner.bin(),
        &argv,
        files,
    );
    let (ares, _) = export(
        &root.join("dup-machine"),
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(ares.status.code(), native.status.code());
    assert_ne!(native.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&native.stderr).contains("duplicate machine config file"));
    assert!(String::from_utf8_lossy(&ares.stderr).contains("duplicate machine config file"));
}

#[test]
fn unsliced_plain_obj_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let obj = concat!(
        "v 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nv 0 0 10\nv 10 0 10\nv 10 10 10\nv 0 10 10\n",
        "f 1 3 2\nf 1 4 3\nf 5 6 7\nf 5 7 8\nf 1 2 6\nf 1 6 5\nf 2 3 7\nf 2 7 6\nf 3 4 8\nf 3 8 7\nf 4 1 5\nf 4 5 8\n"
    );
    matches_native(
        root,
        &runner,
        "plain-obj",
        &[],
        &[("cube.obj", obj.as_bytes())],
    );
}

#[test]
fn unsliced_plain_embedded_dual_matches_native_and_sla_matches_native_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let dual = embedded_plain(
        &runner,
        root,
        "nozzle_diameter",
        serde_json::json!(["0.4", "0.4"]),
    );
    matches_native(root, &runner, "embedded-dual", &[], &[("plain.3mf", &dual)]);
    let sla = embedded_plain(
        &runner,
        root,
        "printer_technology",
        serde_json::json!("SLA"),
    );
    let files: &[(&str, &[u8])] = &[("plain.3mf", &sla)];
    let argv = ["--export-3mf", "out.3mf", "plain.3mf"];
    let (native, native_dir) = export(
        &root.join("embedded-sla"),
        "native",
        runner.bin(),
        &argv,
        files,
    );
    let (ares, ares_dir) = export(
        &root.join("embedded-sla"),
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(ares.status.code(), native.status.code());
    assert_ne!(native.status.code(), Some(0));
    for dir in [&native_dir, &ares_dir] {
        let report: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap();
        assert_eq!(
            report["error_string"],
            "Unsupported printer technology (not FDM)."
        );
    }
}

#[test]
fn unsliced_saved_machine_switch_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = saved_base(&runner, root);
    let (settings, filament) = presets(root);
    let machine_path = settings.split(';').next().unwrap();
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(machine_path).unwrap()).unwrap();
    machine["name"] = serde_json::json!("Other Machine");
    let other = root.join("machine_other.json");
    fs::write(&other, serde_json::to_vec(&machine).unwrap()).unwrap();
    let other = other.to_string_lossy().into_owned();
    matches_native(
        root,
        &runner,
        "saved-other-machine",
        &["--load-settings", &other, "--load-filaments", &filament],
        &[("saved.3mf", &saved)],
    );
}

#[test]
fn unsliced_cli_options_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = plain();
    let (settings, filament) = presets(root);
    let files: &[(&str, &[u8])] = &[("plain.3mf", &input)];
    for (case, args) in [
        ("min-save", vec!["--min-save"]),
        ("load-defaultfila", vec!["--load-defaultfila"]),
        ("enable-timelapse", vec!["--enable-timelapse=1"]),
        ("export-statistics", vec!["--export-statistics"]),
        ("orient2", vec!["--orient", "2"]),
        (
            "slice2-presets",
            vec![
                "--slice",
                "2",
                "--load-settings",
                &settings,
                "--load-filaments",
                &filament,
            ],
        ),
    ] {
        matches_native(root, &runner, case, &args, files);
    }
}

#[test]
fn unsliced_saved_min_save_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = saved_base(&runner, root);
    matches_native(
        root,
        &runner,
        "saved-min-save",
        &["--min-save"],
        &[("saved.3mf", &saved)],
    );
}
