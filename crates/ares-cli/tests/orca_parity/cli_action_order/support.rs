#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use serde_json::Value;

use crate::{
    case_support::cli_cases::cli_slicedata_load::{export_cache_named, modified, save_project},
    cli_retained_input::normalize_generator,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

pub(super) use crate::case_support::cli_cases::cli_slicedata_load::case_root;

pub(super) const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
pub(super) const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

pub(super) fn ares_bin() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_ares"))
}

pub(super) fn copy_fixture(dst: &Path, saved: &[u8]) {
    fs::create_dir_all(dst.join("out")).unwrap();
    fs::write(dst.join("saved.3mf"), saved).unwrap();
}

pub(super) fn copy_stl_fixture(dst: &Path) {
    fs::create_dir_all(dst.join("out")).unwrap();
    crate::case_support::cli_mtcpp::write_fixture(dst, true);
}

pub(super) fn written_files(
    root: &Path,
    before: &BTreeMap<String, Vec<u8>>,
) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if !path.extension().is_some_and(|ext| ext == "log") {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut after = BTreeMap::new();
    walk(root, root, &mut after);
    after.retain(|name, bytes| {
        !name.starts_with("tmp/")
            && name != "progress.ndjson"
            && before.get(name).is_none_or(|old| old != bytes)
    });
    after
}

pub(super) fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

pub(super) struct Observed {
    pub(super) code: Option<i32>,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: Vec<u8>,
    pub(super) files: BTreeMap<String, Vec<u8>>,
}

pub(super) fn run_side(bin: &Path, cwd: &Path, args: &[&str], prepare: &dyn Fn(&Path)) -> Observed {
    prepare(cwd);
    let before = snapshot(cwd);
    let tmp = cwd.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let result: Output = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(cwd)
            .env("TMPDIR", &tmp)
            .env("LC_ALL", "C")
            .args(args),
    );
    Observed {
        code: result.status.code(),
        stdout: result.stdout,
        stderr: result.stderr,
        files: written_files(cwd, &before),
    }
}

fn archive_members(data: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
    let mut members = BTreeMap::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let member = entry.name().to_owned();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut bytes).unwrap();
        members.insert(member, bytes);
    }
    members
}

fn compare_archives(name: &str, bytes: &[u8], other: &[u8], root: &Path) {
    let (native, ares) = (archive_members(bytes), archive_members(other));
    assert_eq!(
        native.keys().collect::<Vec<_>>(),
        ares.keys().collect::<Vec<_>>(),
        "{name} members at {root:?}"
    );
    for (member, data) in native {
        if member.ends_with(".md5") {
            continue;
        }
        let other = &ares[&member];
        if member.ends_with(".gcode") {
            assert_eq!(
                normalize_generator(&String::from_utf8_lossy(&data), "OrcaSlicer"),
                normalize_generator(&String::from_utf8_lossy(other), "Ares"),
                "{name}:{member} at {root:?}"
            );
        } else {
            assert_eq!(data, *other, "{name}:{member} at {root:?}");
        }
    }
}

pub(super) fn compare_files(
    native: &BTreeMap<String, Vec<u8>>,
    ares: &BTreeMap<String, Vec<u8>>,
    root: &Path,
) {
    assert_eq!(
        native.keys().collect::<Vec<_>>(),
        ares.keys().collect::<Vec<_>>(),
        "file inventory at {root:?}"
    );
    for (name, bytes) in native {
        let other = &ares[name];
        if name.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(bytes),
                result_comparison_bytes(other),
                "result.json at {root:?}"
            );
        } else if name.ends_with(".gcode") {
            assert_eq!(
                normalize_generator(&String::from_utf8_lossy(bytes), "OrcaSlicer"),
                normalize_generator(&String::from_utf8_lossy(other), "Ares"),
                "{name} at {root:?}"
            );
        } else if name.ends_with(".3mf") {
            compare_archives(name, bytes, other, root);
        } else {
            assert_eq!(bytes, other, "{name} at {root:?}");
        }
    }
}

pub(super) fn compare_case(
    runner: &OrcaRunner,
    name: &str,
    fixture: &[u8],
    prepare: &dyn Fn(&Path),
    (args, exit): (&[&str], i32),
) -> PathBuf {
    let root = case_root(name);
    let native = run_side(runner.bin(), &root.join("native"), args, &|cwd| {
        copy_fixture(cwd, fixture);
        prepare(cwd);
    });
    let ares = run_side(ares_bin(), &root.join("ares"), args, &|cwd| {
        copy_fixture(cwd, fixture);
        prepare(cwd);
    });
    assert_eq!(
        native.code,
        Some(exit),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.code,
        native.code,
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    compare_files(&native.files, &ares.files, &root);
    root
}

pub(super) fn save_mk4(runner: &OrcaRunner) -> (PathBuf, Vec<u8>) {
    let root = case_root("mk4");
    let saved = save_project(runner, &root, MK4);
    (root, saved)
}

pub(super) fn write_cache(cwd: &Path, name: &str, payload: &[u8]) {
    let plate = cwd.join("cache/1");
    fs::create_dir_all(&plate).unwrap();
    fs::write(plate.join(name), payload).unwrap();
}

pub(super) fn cached_mk4(runner: &OrcaRunner) -> (Vec<u8>, String, Vec<u8>) {
    let (root, saved) = save_mk4(runner);
    let (name, raw) = export_cache_named(runner, &root, &saved);
    let payload = modified(&raw, |value| {
        let layers = value["layers"].as_array_mut().unwrap();
        layers.pop();
        layers[1]["height"] = Value::from(0.25);
    });
    (saved, name, payload)
}
