//! Shared harness for sliced 3MF export option parity tests.
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use super::super::compare_sliced_archives;
use crate::{
    case_support::direct_stl_slice::inventory,
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

pub(super) fn run_bin(
    bin: &Path,
    root: &Path,
    engine: &str,
    argv: &[OsString],
) -> std::process::Output {
    let run = root.join(engine);
    let cwd = run.join("cwd");
    let tmp = run.join("tmp");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(run.join("app"));
    let mut command = std::process::Command::new(bin);
    command
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("NO_AT_BRIDGE", "1")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(argv);
    let has_export_slicedata = argv.iter().any(|arg| {
        arg == "--export-slicedata" || arg.to_string_lossy().starts_with("--export-slicedata=")
    });
    if engine == "native" && !has_export_slicedata {
        crate::runner::native_command::run(&mut command, &run.join("capture"))
    } else {
        command.output().unwrap()
    }
}

pub(super) const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
pub(super) const TWO: &str = "tests/parity/saved-many-plates/two-objects.3mf";
pub(super) const STL_DIR: &str = "tests/parity/direct-stl-process-compatibility";
pub(super) const ARCHIVE: &str = "exported.3mf";

pub(super) fn args(prefix: &[&str], extra: &[&str], input: &Path) -> Vec<OsString> {
    prefix
        .iter()
        .chain(extra)
        .map(OsString::from)
        .chain([input.as_os_str().to_owned()])
        .collect()
}

pub(super) fn stl_inputs() -> (String, String, PathBuf) {
    let dir = repo_root().join(STL_DIR);
    let settings = format!(
        "{};{}",
        dir.join("machine.json").display(),
        dir.join("process.json").display()
    );
    let filament = dir.join("filament.json").display().to_string();
    (settings, filament, dir.join("cube10.stl"))
}

pub(super) fn edit_project_settings(
    source: &Path,
    dest: &Path,
    edit: impl FnOnce(&mut Map<String, Value>),
) -> PathBuf {
    let raw = fs::read(source).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&raw)).unwrap();
    let mut config: Value =
        serde_json::from_reader(archive.by_name("Metadata/project_settings.config").unwrap())
            .unwrap();
    edit(config.as_object_mut().unwrap());
    let mut writer = zip::ZipWriter::new(fs::File::create(dest).unwrap());
    for index in 0..archive.len() {
        let member = archive.by_index(index).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            writer
                .start_file(
                    "Metadata/project_settings.config",
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            writer.raw_copy_file(member).unwrap();
        }
    }
    writer.finish().unwrap();
    dest.to_owned()
}

pub(super) fn compare_case(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[OsString],
    (exit, plates, has_archive): (i32, &[u32], bool),
) -> Value {
    fs::create_dir_all(root).unwrap();
    let native = run_bin(runner.bin(), root, "native", argv);
    let ares = run_bin(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(native.status.code(), Some(exit), "Native at {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    let [native_out, ares_out] = ["native", "ares"].map(|s| root.join(s).join("cwd/out"));
    let mut expected = vec!["result.json".to_owned()];
    if has_archive {
        expected.push(ARCHIVE.to_owned());
    }
    expected.extend(plates.iter().map(|p| format!("plate_{p}.gcode")));
    expected.sort_unstable();
    assert_eq!(inventory(&native_out), expected, "Native out at {root:?}");
    assert_eq!(inventory(&ares_out), expected, "Ares out at {root:?}");
    let native_report = fs::read(native_out.join("result.json")).unwrap();
    let ares_report = fs::read(ares_out.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result.json at {root:?}"
    );
    for plate in plates {
        let file = format!("plate_{plate}.gcode");
        compare_ordered_bytes_generator_only(
            &fs::read(native_out.join(&file)).unwrap(),
            &fs::read(ares_out.join(&file)).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{file} at {root:?}: {error}"));
    }
    if has_archive {
        if plates.is_empty() {
            let native_path = native_out.join(ARCHIVE);
            let ares_path = ares_out.join(ARCHIVE);
            crate::case_support::export_3mf::compare_archive_members(
                &crate::case_support::export_3mf::archive_members(&native_path),
                &crate::case_support::export_3mf::archive_members(&ares_path),
                &ares_path,
            );
        } else {
            compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
        }
    }
    serde_json::from_slice(&ares_report).unwrap()
}
