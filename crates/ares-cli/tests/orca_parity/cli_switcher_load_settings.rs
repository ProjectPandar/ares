#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
    process::Command,
};

use serde_json::{Value, json};

use crate::runner::OrcaRunner;

const K1_FRONT: &[u8] = include_bytes!("../../../../tests/parity/seam-paint/k1-front.3mf");
const BLOCK_HOLE: &[u8] =
    include_bytes!("../../../../tests/parity/hole-to-polyhole/block-hole-noisy.3mf");
const INTEGER_CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/klipper-separate-jerk-precision/integer-control.3mf");

#[test]
fn saved_switcher_flags_and_cli_values_apply_on_load_settings_slice_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility");
    let load = format!(
        "{};{}",
        fixtures.join("machine.json").display(),
        fixtures.join("process.json").display()
    );
    let saved_ones = rewrite_project(K1_FRONT, |key, value| {
        if matches!(key, "has_filament_switcher" | "enable_filament_dynamic_map") {
            json!("1")
        } else {
            value
        }
    });
    let block_hole = rewrite_project(BLOCK_HOLE, |key, value| {
        if matches!(key, "has_filament_switcher" | "enable_filament_dynamic_map") {
            json!("0")
        } else {
            value
        }
    });
    let integer_saved = rewrite_project(INTEGER_CONTROL, |key, value| {
        if key == "has_filament_switcher" {
            json!("0")
        } else if key == "enable_filament_dynamic_map" {
            json!("1")
        } else {
            value
        }
    });
    type Case<'a> = (&'a str, &'a [u8], &'a [&'a str], &'a [(&'a str, &'a str)]);
    let cases: [Case<'_>; 4] = [
        (
            "saved-cleared",
            &saved_ones,
            &[],
            &[
                ("has_filament_switcher", "0"),
                ("enable_filament_dynamic_map", "0"),
            ],
        ),
        (
            "saved-cleared-wall-loops",
            &saved_ones,
            &["--wall-loops=5"],
            &[
                ("has_filament_switcher", "0"),
                ("enable_filament_dynamic_map", "0"),
                ("wall_loops", "5"),
            ],
        ),
        (
            "cli-enable",
            &block_hole,
            &["--enable-filament-dynamic-map=1"],
            &[
                ("has_filament_switcher", "0"),
                ("enable_filament_dynamic_map", "1"),
            ],
        ),
        (
            "cli-disable",
            &integer_saved,
            &["--enable-filament-dynamic-map=0"],
            &[
                ("has_filament_switcher", "0"),
                ("enable_filament_dynamic_map", "0"),
            ],
        ),
    ];
    for (label, project, extra, expected) in cases {
        let mut args = vec!["--load-settings", load.as_str()];
        args.extend_from_slice(extra);
        let work = runner.work_dir().join(label);
        let native = run_slice_export(runner.bin(), &work.join("native"), project, &args);
        let ares = run_slice_export(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &work.join("ares"),
            project,
            &args,
        );
        let keys = [
            "has_filament_switcher",
            "enable_filament_dynamic_map",
            "wall_loops",
            "different_settings_to_system",
        ];
        for key in keys {
            assert_eq!(ares.get(key), native.get(key), "{label}: {key}");
        }
        for &(key, value) in expected {
            assert_eq!(
                native.get(key),
                Some(&json!(value)),
                "{label}: Native {key}"
            );
            assert_eq!(ares.get(key), Some(&json!(value)), "{label}: Ares {key}");
        }
    }
}

fn run_slice_export(bin: &Path, work: &Path, project: &[u8], args: &[&str]) -> Value {
    fs::create_dir_all(work.join("out")).unwrap();
    fs::create_dir(work.join("tmp")).unwrap();
    let input = work.join("input.3mf");
    fs::write(&input, project).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(work)
            .env("TMPDIR", work.join("tmp"))
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(["--debug", "0"])
            .args(args)
            .args([
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "x.3mf",
            ])
            .arg(&input),
    );
    fs::write(work.join("stdout"), &result.stdout).unwrap();
    fs::write(work.join("stderr"), &result.stderr).unwrap();
    assert_eq!(
        result.status.code(),
        Some(0),
        "{work:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut archive =
        zip::ZipArchive::new(fs::File::open(work.join("out/x.3mf")).unwrap()).unwrap();
    let mut config = String::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_string(&mut config)
        .unwrap();
    serde_json::from_str(&config).unwrap()
}

fn rewrite_project(input: &[u8], edit: impl Fn(&str, Value) -> Value) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in settings.as_object_mut().unwrap() {
                let replacement = edit(key, value.clone());
                *value = replacement;
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
