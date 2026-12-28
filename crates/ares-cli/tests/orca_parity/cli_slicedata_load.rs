//! Slicedata cache reader fallback parity cases.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::Value;

use crate::{
    cli_retained_input::normalize_generator,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

use super::cli_top_level_slice_actions::{MK4, X1C};

#[path = "cli_slicedata_loaded.rs"]
mod loaded;

pub(super) fn with_settings(saved: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    loaded::with_settings(saved, edits)
}

pub(super) fn case_root(name: &str) -> PathBuf {
    let prefix = format!("cli-slicedata-load-{name}-");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix);
    let root = match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(dir) => builder.tempdir_in(dir),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep();
    for side in ["native", "ares", "plain"] {
        fs::create_dir(root.join(side)).unwrap();
    }
    root
}

pub(super) fn save_project(runner: &OrcaRunner, root: &Path, fixture: &str) -> Vec<u8> {
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let status = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&source)
            .args(["--debug", "0", "--export-3mf", "saved.3mf"])
            .arg(repo_root().join(fixture)),
    )
    .status;
    assert!(status.success(), "Native resave failed at {root:?}");
    fs::read(source.join("saved.3mf")).unwrap()
}

pub(super) fn export_cache_files(
    runner: &OrcaRunner,
    root: &Path,
    saved: &[u8],
) -> Vec<(String, Vec<u8>)> {
    let source = root.join("export");
    fs::create_dir_all(source.join("out/cache")).unwrap();
    fs::write(source.join("saved.3mf"), saved).unwrap();
    let status = crate::runner::native_command::output(
        Command::new(runner.bin()).current_dir(&source).args([
            "--debug",
            "0",
            "--export-slicedata",
            "out/cache",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ]),
    )
    .status;
    assert!(status.success(), "Native cache export failed at {root:?}");
    let plate = source.join("out/cache/1");
    let mut files = fs::read_dir(plate)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read(path).unwrap())
        })
        .collect::<Vec<_>>();
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

pub(super) fn export_cache_named(
    runner: &OrcaRunner,
    root: &Path,
    saved: &[u8],
) -> (String, Vec<u8>) {
    export_cache_files(runner, root, saved)
        .into_iter()
        .next()
        .expect("Native cache export must write an object cache")
}

fn export_cache(runner: &OrcaRunner, root: &Path, saved: &[u8]) -> Vec<u8> {
    export_cache_named(runner, root, saved).1
}

fn repair_polylines(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if key == "polyline"
                    && let Some(points) = child.as_array()
                {
                    *child = repaired_polyline(points);
                } else {
                    repair_polylines(child);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                repair_polylines(item);
            }
        }
        _ => {}
    }
}

fn repaired_polyline(points: &[Value]) -> Value {
    let mut flat = Vec::with_capacity(points.len() * 2);
    for point in points {
        let coords = point.as_array().unwrap();
        flat.push(coords[0].clone());
        flat.push(coords[1].clone());
    }
    serde_json::json!({"points": flat, "arc_fitting": []})
}

pub(super) fn repaired(raw: &[u8]) -> Value {
    let mut value: Value = serde_json::from_slice(raw).unwrap();
    repair_polylines(&mut value);
    value
}

pub(super) fn modified(raw: &[u8], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value = repaired(raw);
    change(&mut value);
    serde_json::to_vec(&value).unwrap()
}

fn cache_payloads(raw: &[u8]) -> Vec<(&'static str, Option<Vec<u8>>)> {
    let corrupt = raw[..raw.len() / 2].to_vec();
    let wrong_hash = modified(raw, |value| {
        let hash = &mut value["layers"][0]["layer_regions"][0]["config_hash"];
        *hash = Value::from(hash.as_u64().unwrap() + 1);
    });
    let missing_identify = modified(raw, |value| {
        value.as_object_mut().unwrap().remove("identify_id");
    });
    let bad_volume = modified(raw, |value| {
        value["first_layer_groups"][0]["volume_ids"][0] = Value::from(99);
    });
    vec![
        ("missing-root", None),
        ("empty-plate", Some(Vec::new())),
        ("corrupt-json", Some(corrupt)),
        ("wrong-hash", Some(wrong_hash)),
        ("missing-identify", Some(missing_identify)),
        ("bad-volume", Some(bad_volume)),
        ("array-form", Some(raw.to_vec())),
    ]
}

pub(super) fn files(dir: &Path) -> BTreeSet<String> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if !path.extension().is_some_and(|ext| ext == "log")
                && !path.starts_with(base.join("cache"))
            {
                out.insert(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out);
    out
}

pub(super) fn normalized(bytes: &[u8], producer: &str) -> String {
    normalize_generator(&String::from_utf8_lossy(bytes), producer)
}

fn write_cache(side: &Path, payload: &Option<Vec<u8>>) {
    let Some(bytes) = payload else {
        return;
    };
    let plate = side.join("cache/1");
    fs::create_dir_all(&plate).unwrap();
    if !bytes.is_empty() {
        fs::write(plate.join("obj_22.json"), bytes).unwrap();
    }
}

pub(super) fn run_bin(bin: &Path, cwd: &Path, args: &[&str]) -> std::process::Output {
    crate::runner::native_command::output(Command::new(bin).current_dir(cwd).args(args))
}

fn compare_case(
    case_root: &Path,
    plain_gcode: &str,
    native: &Output,
    ares: &Output,
) -> Vec<String> {
    let mut report = Vec::new();
    if native.status.code() != Some(0) || ares.status.code() != Some(0) {
        report.push(format!(
            "rc native={:?} ares={:?}",
            native.status.code(),
            ares.status.code()
        ));
    }
    if files(&case_root.join("ares")) != files(&case_root.join("native")) {
        report.push("output inventory differs".to_owned());
    }
    compare_gcode(&mut report, case_root, plain_gcode);
    compare_result(&mut report, case_root);
    report
}

fn compare_gcode(report: &mut Vec<String>, case_root: &Path, plain_gcode: &str) {
    let (Ok(native_bytes), Ok(ares_bytes)) = (
        fs::read(case_root.join("native/out/plate_1.gcode")),
        fs::read(case_root.join("ares/out/plate_1.gcode")),
    ) else {
        report.push("missing gcode".to_owned());
        return;
    };
    let native_norm = normalized(&native_bytes, "OrcaSlicer");
    let ares_norm = normalized(&ares_bytes, "Ares");
    if ares_norm != native_norm {
        report.push("gcode differs from Native".to_owned());
    }
    if ares_norm != plain_gcode {
        report.push("gcode differs from plain slice".to_owned());
    }
}

pub(super) fn compare_result(report: &mut Vec<String>, case_root: &Path) {
    let (Ok(ares_result), Ok(native_result)) = (
        fs::read(case_root.join("ares/out/result.json")),
        fs::read(case_root.join("native/out/result.json")),
    ) else {
        report.push("missing result.json".to_owned());
        return;
    };
    if result_comparison_bytes(&ares_result) != result_comparison_bytes(&native_result) {
        report.push("result.json differs".to_owned());
    }
}

#[test]
fn slicedata_load_fallback_matches_native_on_default_profiles() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut failures = Vec::new();
    for (profile, fixture) in [("mk4", MK4), ("x1c", X1C)] {
        let root = case_root(&format!("fallback-{profile}"));
        let saved = save_project(&runner, &root, fixture);
        let raw = export_cache(&runner, &root, &saved);
        let plain_args = [
            "--debug",
            "0",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ];
        fs::write(root.join("plain/saved.3mf"), &saved).unwrap();
        let plain = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("plain"),
            &plain_args,
        );
        assert!(plain.status.success(), "plain Ares failed: {root:?}");
        let plain_gcode = normalized(
            &fs::read(root.join("plain/out/plate_1.gcode")).unwrap(),
            "Ares",
        );
        for (name, payload) in cache_payloads(&raw) {
            let label = format!("{profile}/{name}");
            let case_root = root.join(name);
            for side in ["native", "ares"] {
                let cwd = case_root.join(side);
                fs::create_dir_all(&cwd).unwrap();
                fs::write(cwd.join("saved.3mf"), &saved).unwrap();
                write_cache(&cwd, &payload);
            }
            let args = [
                "--debug",
                "0",
                "--load-slicedata",
                "cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ];
            let native = run_bin(runner.bin(), &case_root.join("native"), &args);
            let ares = run_bin(
                Path::new(env!("CARGO_BIN_EXE_ares")),
                &case_root.join("ares"),
                &args,
            );
            let report = compare_case(&case_root, &plain_gcode, &native, &ares);
            if !report.is_empty() {
                failures.push(format!("{label}: {}", report.join(", ")));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "fallback mismatches:\n{}",
        failures.join("\n")
    );
}
