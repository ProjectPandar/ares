//! Project and preset text settings decode C-style escapes once at load
//! (`Config.cpp:150-171,983-990`, `Config.cpp:886-930,1035-1052`,
//! `Config.hpp:1177-1181,1219`).

use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::OrcaRunner;
use crate::{
    golden::compare_ordered_bytes_generator_only, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const BASE: &str = "tests/parity/interface-shells/two-region-prism.3mf";
const PRESETS: [&str; 4] = ["machine.json", "process.json", "pla.json", "petg.json"];

fn case_root(name: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("project-text-escapes-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn project_with(edits: &[(&str, Value)]) -> Vec<u8> {
    let base = fs::read(repo_root().join(BASE)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in edits {
                settings[*key] = value.clone();
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, &bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn run(bin: &Path, cwd: &Path, argv: &[&str]) -> std::process::Output {
    crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(argv),
    )
}

fn assert_exit(native: &std::process::Output, ares: &std::process::Output, root: &Path) {
    assert_eq!(native.status.code(), Some(0), "Native at {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "Ares at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
}

fn stage_pair(root: &Path, project: &[u8], extra: &[&str]) -> (PathBuf, PathBuf) {
    let native = root.join("native");
    let ares = root.join("ares");
    for dir in [&native, &ares] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("input.3mf"), project).unwrap();
        for name in extra {
            fs::copy(
                repo_root()
                    .join("tests/parity/bbl-explicit-settings")
                    .join(name),
                dir.join(name),
            )
            .unwrap();
        }
    }
    (native, ares)
}

fn compare_slice(
    runner: &OrcaRunner,
    root: &Path,
    (native, ares): (&Path, &Path),
    input: &str,
    argv: &[&str],
) {
    let native_run = run(runner.bin(), native, argv);
    let ares_run = run(Path::new(env!("CARGO_BIN_EXE_ares")), ares, argv);
    assert_exit(&native_run, &ares_run, root);
    let native_out = native.join("out");
    let ares_out = ares.join("out");
    let mut native_names: Vec<_> = fs::read_dir(&native_out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    let mut ares_names: Vec<_> = fs::read_dir(&ares_out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    native_names.sort_unstable();
    ares_names.sort_unstable();
    assert_eq!(ares_names, native_names, "inventory {input} at {root:?}");
    let native_gcode = fs::read(native_out.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_out.join("plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("gcode {input} at {root:?}: {error}"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "report {input} at {root:?}"
    );
}

fn archive_members(path: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut archive = ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut member = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            (member.name().to_owned(), bytes)
        })
        .collect()
}

fn assert_routes(runner: &OrcaRunner, root: &Path, project: &[u8], label: &str) {
    let (native, ares) = stage_pair(root, project, &[]);
    let slice_argv = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    compare_slice(runner, root, (&native, &ares), label, &slice_argv);

    let settings_argv = [
        "--debug",
        "0",
        "--export-settings",
        "settings.json",
        "input.3mf",
    ];
    let native_run = run(runner.bin(), &native, &settings_argv);
    let ares_run = run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &settings_argv);
    assert_exit(&native_run, &ares_run, root);
    assert_eq!(
        fs::read(ares.join("settings.json")).unwrap(),
        fs::read(native.join("settings.json")).unwrap(),
        "settings {label} at {root:?}"
    );

    let export_dir = root.join("export");
    let (export_native, export_ares) = stage_pair(&export_dir, project, &[]);
    let export_argv = ["--debug", "0", "--export-3mf", "saved.3mf", "input.3mf"];
    let native_run = run(runner.bin(), &export_native, &export_argv);
    let ares_run = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &export_ares,
        &export_argv,
    );
    assert_exit(&native_run, &ares_run, &export_dir);
    let native_saved = export_native.join("saved.3mf");
    let ares_saved = export_ares.join("saved.3mf");
    assert_eq!(
        archive_members(&ares_saved),
        archive_members(&native_saved),
        "saved 3mf {label} at {root:?}"
    );

    let slice_dir = root.join("saved-slice");
    let (slice_native, slice_ares) = stage_pair(&slice_dir, &[], &[]);
    fs::write(
        slice_native.join("saved.3mf"),
        fs::read(&native_saved).unwrap(),
    )
    .unwrap();
    fs::write(
        slice_ares.join("saved.3mf"),
        fs::read(&native_saved).unwrap(),
    )
    .unwrap();
    let saved_argv = [
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    compare_slice(
        runner,
        &slice_dir,
        (&slice_native, &slice_ares),
        label,
        &saved_argv,
    );
}

macro_rules! scalar_routes {
    ($name:ident, $option:literal, $value:expr) => {
        #[test]
        fn $name() {
            let Some(runner) = OrcaRunner::from_env().unwrap() else {
                return;
            };
            let root = case_root(stringify!($name));
            let project = project_with(&[($option, json!($value))]);
            assert_routes(
                &runner,
                &root,
                &project,
                concat!($option, "=", stringify!($value)),
            );
        }
    };
}

scalar_routes!(start_gcode_literal_newline, "machine_start_gcode", r"\n");
scalar_routes!(start_gcode_backslash_pair, "machine_start_gcode", r"\\");
scalar_routes!(start_gcode_pair_then_n, "machine_start_gcode", r"\\n");
scalar_routes!(start_gcode_quote_escape, "machine_start_gcode", r#"\""#);
scalar_routes!(start_gcode_other_escape, "machine_start_gcode", r"\x");
scalar_routes!(start_gcode_real_newline, "machine_start_gcode", "\n");
scalar_routes!(start_gcode_real_tab, "machine_start_gcode", "\t");
scalar_routes!(start_gcode_trailing_backslash, "machine_start_gcode", "\\");

scalar_routes!(change_filament_pair_then_n, "change_filament_gcode", r"\\n");
scalar_routes!(notes_quote_escape, "notes", r#"\""#);
scalar_routes!(printer_model_other_escape, "printer_model", r"\x");
scalar_routes!(filename_format_backslash_pair, "filename_format", r"\\");

#[test]
fn text_arrays_preserve_json_members_across_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("arrays");
    let project = project_with(&[
        ("filament_start_gcode", json!([r"\n", r"\\n"])),
        ("filament_notes", json!([r#"\""#, r"\x"])),
        ("compatible_printers", json!([r"\\", r"\n"])),
    ]);
    assert_routes(&runner, &root, &project, "arrays");
}

#[test]
fn load_settings_scalar_text_decodes_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("load-settings");
    let project = fs::read(repo_root().join(BASE)).unwrap();
    let (native, ares) = stage_pair(&root, &project, &PRESETS);
    for dir in [&native, &ares] {
        let path = dir.join("machine.json");
        let mut machine: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        machine["machine_start_gcode"] = json!(r"\n");
        fs::write(&path, serde_json::to_vec(&machine).unwrap()).unwrap();
    }
    let argv = [
        "--debug",
        "0",
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "pla.json;pla.json",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    compare_slice(&runner, &root, (&native, &ares), "load-settings", &argv);
}

#[test]
fn cli_scalar_override_decodes_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("override");
    let project = fs::read(repo_root().join(BASE)).unwrap();
    let (native, ares) = stage_pair(&root, &project, &[]);
    let argv = [
        "--debug",
        "0",
        "--machine-start-gcode=\\n",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    compare_slice(&runner, &root, (&native, &ares), "override", &argv);
}
