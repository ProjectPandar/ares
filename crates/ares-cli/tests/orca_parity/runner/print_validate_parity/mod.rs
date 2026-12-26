#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Map, Value};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    artifacts,
    case_support::invoke_cli,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

mod allow_mix_temp_all_plates;
mod collision_volume_config;
mod sequential_volumes;
mod stl_no_check;

pub(super) fn patch_project_settings(
    fixture: &str,
    dest: &Path,
    patch: impl FnOnce(&mut Map<String, Value>),
) {
    let mut patch = Some(patch);
    let source = fs::read(repo_root().join(fixture)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config"
            && let Some(patch) = patch.take()
        {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            patch(value.as_object_mut().unwrap());
            bytes = serde_json::to_vec_pretty(&value).unwrap();
        }
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    let out = writer.finish().unwrap().into_inner();
    fs::write(dest, out).unwrap();
}

pub(super) fn compare_cli_run(
    prefix: &str,
    argv: &[&str],
    expected_exit: i32,
    compare_log_exact: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        assert_eq!(invoke_cli(bin, cwd, argv), Some(expected_exit), "{cwd:?}");
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("ares").join(channel)).unwrap(),
            fs::read(root.join("native").join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    let native_res = fs::read(native.join("out/result.json")).unwrap();
    let ares_res = fs::read(ares.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_res),
        result_comparison_bytes(&native_res),
        "result.json: {root:?}"
    );
    let native_log = native.join("00000.log");
    let ares_log = ares.join("00000.log");
    if compare_log_exact {
        assert_eq!(
            ares_log.exists(),
            native_log.exists(),
            "00000.log presence: {root:?}"
        );
        if native_log.exists() {
            assert_eq!(
                fs::read(&ares_log).unwrap(),
                fs::read(&native_log).unwrap(),
                "00000.log: {root:?}"
            );
        }
    } else if ares_log.exists() {
        let log_text = fs::read_to_string(&ares_log).unwrap();
        assert!(
            !log_text.contains("got error when validate:"),
            "unexpected validation error in 00000.log: {root:?}"
        );
    }
}
