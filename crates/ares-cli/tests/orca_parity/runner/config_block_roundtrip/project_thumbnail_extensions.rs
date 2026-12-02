use std::{fs, path::Path};

use super::super::{
    OrcaRunner,
    application::{self, cli_command, project_supply},
    repo_root,
    stages::{self, FailureKind, Stage, StageError},
};
use super::project_preset_refresh::replace_settings;
use crate::golden::compare_ordered_bytes_generator_only;
use serde_json::{Value, json};

const PLAIN_PROJECT: &str = "tests/parity/crosshatch-ordering/control.3mf";

#[test]
fn neptune_3_slices_with_authored_colpic_suffix_in_installed_catalog() {
    compare_stock("neptune-3-max-0.2.3mf");
}

#[test]
fn neptune_4_slices_with_authored_colpic_suffix_in_installed_catalog() {
    compare_stock("neptune-4-0.4.3mf");
}

#[test]
fn catalog_backed_project_keeps_plain_png_and_colpic_extensions() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = fs::read(repo_root().join(PLAIN_PROJECT)).unwrap();
    let mut settings = application::settings(&project).unwrap();
    settings.insert("thumbnails".to_owned(), json!("32x32/PNG,48x48/COLPIC"));
    let native = compare(&runner, &replace_settings(&project, &settings));
    assert!(
        native
            .lines()
            .any(|line| line == "; thumbnails = 32x32/PNG, 48x48/COLPIC")
    );
}

#[test]
fn machine_preset_rejects_unknown_first_thumbnail_extension() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let machine = runner.work.join("invalid-machine.json");
    fs::write(
        &machine,
        json!({
            "type": "machine",
            "name": "Invalid thumbnail example",
            "from": "User",
            "version": "2.5.0.0",
            "inherits": "",
            "thumbnails": "32x32/NOT_A_FORMAT/PNG"
        })
        .to_string(),
    )
    .unwrap();
    let project = repo_root().join(PLAIN_PROJECT);
    let log = runner.work.join("native.log");
    let native_out = runner.work.join("native");
    let error = native_slice(
        &runner,
        &project,
        &native_out,
        &[
            "--load-settings",
            machine.to_str().unwrap(),
            "--debug",
            "3",
            "--logfile",
            log.to_str().unwrap(),
        ],
    )
    .expect_err("Native accepted an unknown thumbnail extension");
    assert_eq!(error.kind, FailureKind::Process);
    let result: Value =
        serde_json::from_slice(&fs::read(native_out.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["return_code"], -5);
    assert!(!native_out.join("plate_1.gcode").exists());
    let log = fs::read_to_string(log).unwrap();
    let reason = log
        .lines()
        .find_map(|line| line.strip_prefix(" - "))
        .unwrap();
    assert_eq!(reason, "Some extension in the input is invalid");

    let ares_out = runner.work.join("ares.gcode");
    let ares = cli_command()
        .args(["slice", "--plate", "1", "--load-settings"])
        .arg(machine)
        .arg("-o")
        .arg(&ares_out)
        .arg(project)
        .output()
        .unwrap();
    fs::write(runner.work.join("ares.stderr"), &ares.stderr).unwrap();
    assert!(
        !ares.status.success() && !ares_out.exists(),
        "{:?}",
        runner.work
    );
    let diagnostic = String::from_utf8(ares.stderr).unwrap();
    assert_eq!(diagnostic.trim_end().rsplit_once(": ").unwrap().1, reason);
}

fn compare_stock(fixture: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = fs::read(
        repo_root()
            .join("tests/parity/stock-catalog-thumbnails")
            .join(fixture),
    )
    .unwrap();
    compare(&runner, &project);
}

fn compare(runner: &OrcaRunner, project: &[u8]) -> String {
    let supply = project_supply()
        .unwrap()
        .expect("installed project preset catalog");
    let project_path = runner.work.join("input.3mf");
    fs::write(&project_path, project).unwrap();
    let native_out = runner.work.join("native");
    native_slice(runner, &project_path, &native_out, &[])
        .unwrap_or_else(|error| panic!("Native slice: {error}; {:?}", runner.work));
    let native = fs::read(native_out.join("plate_1.gcode")).unwrap();

    let ares_out = runner.work.join("ares.gcode");
    let ares = cli_command()
        .args(["slice", "--plate", "1", "--project-preset-catalog"])
        .arg(&supply.catalog_path)
        .arg("-o")
        .arg(&ares_out)
        .arg(project_path)
        .output()
        .unwrap();
    fs::write(runner.work.join("ares.stderr"), &ares.stderr).unwrap();
    assert!(
        ares.status.success(),
        "Ares slice: {}; {:?}",
        String::from_utf8_lossy(&ares.stderr),
        runner.work
    );
    let ares = fs::read(ares_out).unwrap();
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("whole G-code: {error}; {:?}", runner.work));
    String::from_utf8(native).unwrap()
}

fn native_slice(
    runner: &OrcaRunner,
    project: &Path,
    output: &Path,
    extra: &[&str],
) -> Result<(), StageError> {
    fs::create_dir(output).unwrap();
    stages::run_live_with_env(
        runner.bin(),
        ["--slice", "0", "--outputdir", output.to_str().unwrap()]
            .into_iter()
            .chain(extra.iter().copied())
            .chain([project.to_str().unwrap()])
            .map(str::to_owned),
        &[("LC_ALL", "C")],
        Stage::Slice,
        &runner.work,
    )
}
