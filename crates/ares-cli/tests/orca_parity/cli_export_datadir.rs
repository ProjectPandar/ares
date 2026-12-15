#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use super::{
    cli_no_check::{inventory, run},
    export_3mf::archive_members,
};
use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

#[derive(Clone, Copy)]
enum Root {
    Empty,
    New,
    Existing,
    Blocked,
}

#[test]
fn empty_root_leaves_project_export_in_place() {
    compare(&["--export-3mf", "out/model.3mf"], Root::Empty);
}

#[test]
fn new_root_before_project_export() {
    compare(&["--export-3mf", "out/model.3mf"], Root::New);
}

#[test]
fn existing_root_after_project_export() {
    compare(&["--export-3mf", "out/model.3mf"], Root::Existing);
}

#[test]
fn new_root_before_stl_export() {
    compare(&["--export-stl"], Root::New);
}

#[test]
fn new_root_before_multiple_stl_export() {
    compare(&["--export-stls", "out/plural"], Root::New);
}

#[test]
fn new_root_before_settings_export() {
    compare(&["--export-settings", "out/settings.json"], Root::New);
}

#[test]
fn existing_root_after_settings_stdout() {
    compare(&["--export-settings", "-"], Root::Existing);
}

#[test]
fn new_root_before_info() {
    compare(&["--info"], Root::New);
}

#[test]
fn blocked_root_prevents_project_export() {
    compare(&["--export-3mf", "out/model.3mf"], Root::Blocked);
}

#[test]
fn blocked_root_prevents_stl_export() {
    compare(&["--export-stl"], Root::Blocked);
}

#[test]
fn blocked_root_prevents_multiple_stl_export() {
    compare(&["--export-stls", "out/plural"], Root::Blocked);
}

#[test]
fn blocked_root_prevents_settings_export() {
    compare(&["--export-settings", "out/settings.json"], Root::Blocked);
}

#[test]
fn blocked_root_prevents_info() {
    compare(&["--info"], Root::Blocked);
}

fn compare(action: &[&str], state: Root) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("export-datadir-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixtures = repo_root().join("tests/parity");
    let mut args: Vec<OsString> = Vec::new();
    if action[0] == "--export-settings" || action[0] == "--export-3mf" {
        let dir = if action[0] == "--export-settings" {
            fixtures.join("cli-explicit-machine-limits")
        } else {
            fixtures.join("validation/load-settings-3mf")
        };
        let filament = if action[0] == "--export-settings" {
            "filament.json"
        } else {
            "compatible-filament-0.json"
        };
        args.extend([
            "--load-settings".into(),
            format!(
                "{}/machine.json;{}/process.json",
                dir.display(),
                dir.display()
            )
            .into(),
            "--load-filaments".into(),
            dir.join(filament).into(),
        ]);
    }
    let dir = if matches!(state, Root::Empty) {
        ""
    } else {
        "data/nested"
    };
    let data = ["--datadir", dir];
    if matches!(state, Root::New) {
        args.extend(data.map(OsString::from));
    }
    args.extend(action.iter().map(OsString::from));
    if !matches!(state, Root::New) {
        args.extend(data.map(OsString::from));
    }
    args.push(fixtures.join("cube10.stl").into());
    fs::write(root.join("argv"), format!("{args:?}\n")).unwrap();
    let observe = |bin: &Path, engine: &str| {
        let cwd = root.join("cwd");
        fs::create_dir(&cwd).unwrap();
        match state {
            Root::Existing => {
                fs::create_dir_all(cwd.join("data/nested")).unwrap();
                fs::write(cwd.join("data/nested/keep"), b"keep").unwrap();
            }
            Root::Blocked => fs::write(cwd.join("data"), b"keep").unwrap(),
            Root::New | Root::Empty => {}
        }
        let result = run(bin, &root, engine, &args);
        let cwd = root.join(engine).join("cwd");
        if matches!(state, Root::Blocked) {
            assert_eq!(result.status.code(), Some(254), "{cwd:?}");
            assert_eq!(
                result.stderr,
                b"Could not create data directory: data/nested\nsetup params error\n"
            );
            assert_eq!(inventory(&cwd), ["data", "out/"], "{cwd:?}");
            assert_eq!(fs::read(cwd.join("data")).unwrap(), b"keep");
            return None;
        }
        assert!(result.status.success(), "{cwd:?}: {result:?}");
        assert!(result.stderr.is_empty(), "{cwd:?}: {result:?}");
        let data = cwd.join("data");
        match state {
            Root::Empty => assert!(!data.exists()),
            Root::Existing => {
                assert_eq!(inventory(&data), ["nested/", "nested/keep"]);
                assert_eq!(fs::read(data.join("nested/keep")).unwrap(), b"keep");
            }
            Root::New => assert_eq!(inventory(&data), ["nested/"]),
            Root::Blocked => unreachable!(),
        }
        let report = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        let product = match action {
            ["--export-3mf", file] => archive_members(&cwd.join(file)),
            ["--export-stl"] => vec![(
                "stl".into(),
                fs::read(cwd.join("stl/obj_1_cube10.stl")).unwrap(),
            )],
            ["--export-stls", dir] => vec![(
                "stl".into(),
                fs::read(cwd.join(dir).join("obj_1_cube10.stl")).unwrap(),
            )],
            ["--info"] | ["--export-settings", "-"] => {
                assert!(!result.stdout.is_empty());
                Vec::new()
            }
            ["--export-settings", file] => {
                vec![("settings".into(), fs::read(cwd.join(file)).unwrap())]
            }
            _ => unreachable!(),
        };
        Some((report, result.stdout, product))
    };
    let native = observe(runner.bin(), "native");
    let ares = observe(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert!(native == ares, "export differs at {root:?}");
}
