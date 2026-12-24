#![cfg(target_os = "linux")]
//! Saved-project refresh matrix: mod projects with
//! one-value saved variants, process `compatible_printers`, and
//! `--uptodate` combined with `--load-filaments` (`OrcaSlicer.cpp:2539-3406`).
use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::cli_run,
    runner::{OrcaRunner, repo_root},
};

#[path = "uptodate_saved_matrix/support.rs"]
mod support;

use support::{FIXTURES, compare_output, fixture, profile, write_mod};

#[test]
fn saved_project_refresh_matrix_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("uptodate-saved-matrix-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let mods = root.path().join("mod");
    fs::create_dir_all(&mods).unwrap();
    for (name, rel) in FIXTURES {
        write_mod(&mods.join(format!("{name}.3mf")), &repo_root().join(rel));
    }
    let machine = profile("Snapmaker/machine/Snapmaker J1 (0.4 nozzle).json");
    let endpoint_process =
        profile("Snapmaker/process/0.16 Optimal @Snapmaker J1 (0.4 nozzle).json");
    let core_machine = profile("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let core_process = profile("Prusa/process/0.20mm SPEED @CORE One 0.4.json");
    let generic_pla = profile("OrcaFilamentLibrary/filament/Generic PLA @System.json");
    let x1c_pla = profile("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let x1c_matte = profile("BBL/filament/Bambu PLA Matte @BBL X1C.json");
    let h2c_pla = profile("BBL/filament/Bambu PLA Basic @BBL H2C 0.8 nozzle.json");
    let h2c_tpu = profile("BBL/filament/Bambu TPU 85A @BBL H2C.json");
    let k1_pla = profile("Creality/filament/Generic PLA HF @Creality.json");

    let mut rows: Vec<(String, Vec<String>, String, &str)> = Vec::new();
    let mod_path = |name: &str| {
        mods.join(format!("{name}.3mf"))
            .to_string_lossy()
            .into_owned()
    };
    for (name, files) in [
        ("voron-outer1234_5", generic_pla.as_str()),
        ("x1c-stock", x1c_pla.as_str()),
        ("fractional-z-exact", &format!("{x1c_pla};{x1c_matte}")),
        ("h2c-0.8-right-tpu", &format!("{h2c_pla};{h2c_tpu}")),
    ] {
        let project = mod_path(name);
        let flags = vec![
            "--uptodate".to_owned(),
            "--uptodate-filaments".to_owned(),
            files.to_owned(),
        ];
        for action in ["slice", "export-3mf", "export-settings"] {
            rows.push((
                format!("uptodate-filaments/{name}/{action}"),
                flags.clone(),
                project.clone(),
                action,
            ));
        }
    }
    let endpoint = mod_path("endpoint-contact");
    let fractional = mod_path("fractional-z-exact");
    let core = mod_path("core-one-single-pla");
    for (label, project, flags, action) in [
        (
            "machine-dirty/uptodate",
            &endpoint,
            vec!["--uptodate"],
            "export-settings",
        ),
        (
            "machine-dirty/uptodate-settings",
            &endpoint,
            vec!["--uptodate", "--uptodate-settings", machine.as_str()],
            "export-settings",
        ),
        (
            "machine-dirty/only-uptodate-settings",
            &endpoint,
            vec!["--uptodate-settings", machine.as_str()],
            "export-settings",
        ),
        (
            "machine-dirty/slice",
            &endpoint,
            vec!["--uptodate", "--slice", "0", "--outputdir", "out"],
            "slice",
        ),
        (
            "process-dirty/uptodate",
            &fractional,
            vec!["--uptodate"],
            "export-settings",
        ),
        (
            "process-dirty/uptodate-settings",
            &fractional,
            vec!["--uptodate", "--uptodate-settings", core_machine.as_str()],
            "export-settings",
        ),
        (
            "process-dirty/only-uptodate-settings",
            &fractional,
            vec!["--uptodate-settings", core_machine.as_str()],
            "export-settings",
        ),
        (
            "process-condition/uptodate-settings",
            &endpoint,
            vec![
                "--uptodate",
                "--uptodate-settings",
                endpoint_process.as_str(),
            ],
            "export-settings",
        ),
        (
            "process-condition/slice",
            &endpoint,
            vec![
                "--uptodate",
                "--uptodate-settings",
                endpoint_process.as_str(),
                "--slice",
                "0",
                "--outputdir",
                "out",
            ],
            "slice",
        ),
        (
            "process-compatible/uptodate-settings",
            &core,
            vec!["--uptodate", "--uptodate-settings", core_process.as_str()],
            "export-settings",
        ),
        (
            "load-and-refresh/k1-adaptive",
            &fixture("x1c-stock").replace("x1c-stock.3mf", "k1-adaptive.3mf"),
            vec![
                "--uptodate",
                "--uptodate-filaments",
                k1_pla.as_str(),
                "--load-filaments",
                k1_pla.as_str(),
            ],
            "export-settings",
        ),
    ] {
        rows.push((
            label.to_owned(),
            flags.into_iter().map(str::to_owned).collect(),
            project.clone(),
            action,
        ));
    }
    for (label, project, files) in [
        (
            "load-and-refresh/voron",
            fixture("voron-outer1234_5"),
            vec![generic_pla.clone()],
        ),
        (
            "load-and-refresh/x1c",
            fixture("x1c-stock"),
            vec![x1c_pla.clone()],
        ),
        (
            "load-and-refresh/fractional",
            fixture("fractional-z-exact"),
            vec![x1c_pla.clone(), x1c_matte.clone()],
        ),
        (
            "load-and-refresh/h2c",
            fixture("h2c-0.8-right-tpu"),
            vec![h2c_pla.clone(), h2c_tpu.clone()],
        ),
        (
            "load-and-refresh/endpoint",
            fixture("endpoint-contact"),
            vec![profile("Snapmaker/filament/Snapmaker J1 PLA.json"); 2],
        ),
    ] {
        let list = files.join(";");
        rows.push((
            label.to_owned(),
            vec![
                "--uptodate".to_owned(),
                "--uptodate-filaments".to_owned(),
                list.clone(),
                "--load-filaments".to_owned(),
                list,
            ],
            project,
            "export-settings",
        ));
    }

    let mut failures = Vec::new();
    for (index, (label, flags, project, action)) in rows.iter().enumerate() {
        let case = root.path().join(format!("row-{index}"));
        let action_args: Vec<String> = match *action {
            "slice" if flags.iter().any(|arg| arg == "--slice") => flags.clone(),
            "slice" => [
                flags.as_slice(),
                &[
                    "--slice".to_owned(),
                    "0".to_owned(),
                    "--outputdir".to_owned(),
                    "out".to_owned(),
                ],
            ]
            .concat(),
            "export-3mf" => [
                flags.as_slice(),
                &["--export-3mf".to_owned(), "out/model.3mf".to_owned()],
            ]
            .concat(),
            _ => [
                flags.as_slice(),
                &[
                    "--export-settings".to_owned(),
                    "out/settings.json".to_owned(),
                ],
            ]
            .concat(),
        };
        let native_args: Vec<OsString> = ["--debug".to_owned(), "0".to_owned()]
            .into_iter()
            .chain(action_args.clone())
            .chain([project.clone()])
            .map(OsString::from)
            .collect();
        let ares_args: Vec<OsString> = ["--debug".to_owned(), "0".to_owned()]
            .into_iter()
            .chain(action_args)
            .chain([project.clone()])
            .map(OsString::from)
            .collect();
        let native = cli_run(runner.bin(), &case, "native", &native_args);
        let ares = cli_run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case,
            "ares",
            &ares_args,
        );
        let mut differences = Vec::new();
        if native.status.code() != ares.status.code() {
            differences.push(format!(
                "exit native={:?} ares={:?}",
                native.status.code(),
                ares.status.code()
            ));
        }
        if differences.is_empty()
            && native.status.success()
            && let Some(diff) =
                compare_output(action, &case.join("native/cwd"), &case.join("ares/cwd"))
        {
            differences.push(diff);
        }
        if !differences.is_empty() {
            failures.push(format!("{label}: {}", differences.join("; ")));
        }
    }
    assert!(
        failures.is_empty(),
        "refresh matrix differs from Native ({} rows, {} failures; {}):\n{}",
        rows.len(),
        failures.len(),
        root.path().display(),
        failures.join("\n")
    );
}
