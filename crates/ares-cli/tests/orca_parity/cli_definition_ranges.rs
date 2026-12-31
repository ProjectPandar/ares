#![cfg(target_os = "linux")]
//! Command-line proof for the `retract_lift_above`/`retract_lift_below` range
//! definitions (PrintConfig.cpp:6238-6252, 6278-6290).

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::cli_random_differences::harness::normalize_text;

struct Observed {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_side(
    bin: &Path,
    root: &Path,
    engine: &str,
    input: &[u8],
    name: &str,
    args: &[&str],
) -> Observed {
    let run = root.join(engine);
    let cwd = run.join("cwd");
    let presets = cwd.join("presets");
    fs::create_dir_all(&presets).unwrap();
    let fixtures = crate::runner::repo_root().join("tests/parity");
    for preset in ["machine.json", "process.json", "filament.json"] {
        fs::copy(fixtures.join("arachne").join(preset), presets.join(preset)).unwrap();
    }
    fs::write(cwd.join(name), input).unwrap();
    let tmp = run.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(run.join("app"));
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .args(args)
        .arg(name)
        .output()
        .unwrap();
    Observed {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
    }
}

fn compare_case(label: &str, input: &[u8], name: &str, args: &[&str]) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-definition-range-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = run_side(runner.bin(), &root, "native", input, name, args);
    let ares = run_side(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        input,
        name,
        args,
    );
    assert_eq!(ares.code, native.code, "{label}: exit; {root:?}");
    for (channel, left, right) in [
        ("stdout", native.stdout, ares.stdout),
        ("stderr", native.stderr, ares.stderr),
    ] {
        assert_eq!(
            normalize_text(&right, &root.join("ares/cwd")),
            normalize_text(&left, &root.join("native/cwd")),
            "{label}: {channel} differs; {root:?}"
        );
    }
}

fn embedded_project(key: &str) -> Vec<u8> {
    let fixture =
        crate::runner::repo_root().join("tests/parity/placeholder-rounding-results/floor.3mf");
    let source = fs::read(fixture).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings[key] = serde_json::json!(["-1"]);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn negative_retract_lift_ranges_match_native_cli_and_embedded() {
    let cube = fs::read(
        crate::runner::repo_root().join("tests/parity/cli-explicit-machine-limits/cube10.stl"),
    )
    .unwrap();
    for key in ["retract_lift_below", "retract_lift_above"] {
        let flag = format!("--{}", key.replace('_', "-"));
        let args = [
            "--slice",
            "0",
            "--outputdir",
            "out",
            "--load-settings",
            "presets/machine.json;presets/process.json",
            "--load-filaments",
            "presets/filament.json",
            flag.as_str(),
            "-1",
        ];
        compare_case(&format!("cli-{key}"), &cube, "cube10.stl", &args);
        compare_case(
            &format!("embedded-{key}"),
            &embedded_project(key),
            "floor.3mf",
            &["--slice", "0", "--outputdir", "out"],
        );
    }
}
