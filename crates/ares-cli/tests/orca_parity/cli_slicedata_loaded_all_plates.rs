//! All-plates (`--slice 0`) `--load-slicedata` parity and per-plate fallback
//! (`OrcaSlicer.cpp:7093-7112`).
#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::{fs, path::Path};

use serde_json::Value;

use crate::runner::{OrcaRunner, repo_root};

use super::super::{case_root, compare_result, files, normalized, repaired, run_bin};
use super::combined;

const TWO_OBJECTS: &str = "tests/parity/saved-many-plates/two-objects.3mf";

fn export_all_plate_caches(
    runner: &OrcaRunner,
    root: &Path,
    saved: &[u8],
) -> Vec<(u32, String, Value)> {
    let source = root.join("export");
    fs::create_dir_all(source.join("out/cache")).unwrap();
    fs::write(source.join("saved.3mf"), saved).unwrap();
    let status = Command::new(runner.bin())
        .current_dir(&source)
        .args([
            "--debug",
            "0",
            "--export-slicedata",
            "out/cache",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "saved.3mf",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "Native cache export failed at {root:?}");
    let mut entries = Vec::new();
    for plate in [1_u32, 2] {
        let dir = source.join("out/cache").join(plate.to_string());
        let mut names = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        names.sort();
        for name in names {
            let raw = fs::read(dir.join(&name)).unwrap();
            let mut value = repaired(&raw);
            let layers = value["layers"].as_array_mut().unwrap();
            assert!(layers.len() > 3, "expected >3 layers in {name}");
            layers.truncate(layers.len() - 2);
            entries.push((plate, name, value));
        }
    }
    entries
}

fn write_all_caches(cwd: &Path, saved: &[u8], entries: &[(u32, String, Value)]) {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join("saved.3mf"), saved).unwrap();
    for (plate, name, value) in entries {
        let dir = cwd.join("cache").join(plate.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), serde_json::to_vec(value).unwrap()).unwrap();
    }
}

#[test]
fn slicedata_load_all_plates_mutated_cache_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("all-plates-mutated");
    let saved = fs::read(repo_root().join(TWO_OBJECTS)).unwrap();
    let entries = export_all_plate_caches(&runner, &root, &saved);

    let plain_cwd = root.join("plain");
    fs::write(plain_cwd.join("saved.3mf"), &saved).unwrap();
    let plain = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &plain_cwd,
        &[
            "--debug",
            "0",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "saved.3mf",
        ],
    );
    assert!(
        plain.status.success(),
        "plain Ares failed: {}",
        combined(&plain)
    );

    let case = root.join("loaded");
    for side in ["native", "ares"] {
        write_all_caches(&case.join(side), &saved, &entries);
    }
    let args = [
        "--debug",
        "0",
        "--load-slicedata",
        "cache",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &case.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case.join("ares"),
        &args,
    );
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native: {}",
        combined(&native)
    );
    assert_eq!(ares.status.code(), Some(0), "Ares: {}", combined(&ares));
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(files(&case.join("ares")), files(&case.join("native")));
    for plate in [1, 2] {
        let file = format!("out/plate_{plate}.gcode");
        let native_norm = normalized(
            &fs::read(case.join("native").join(&file)).unwrap(),
            "OrcaSlicer",
        );
        let ares_norm = normalized(&fs::read(case.join("ares").join(&file)).unwrap(), "Ares");
        let plain_norm = normalized(&fs::read(plain_cwd.join(&file)).unwrap(), "Ares");
        assert_ne!(native_norm, plain_norm, "plate {plate} cache had no effect");
        assert_eq!(
            ares_norm, native_norm,
            "plate {plate} G-code differs at {case:?}"
        );
    }
    let mut report = Vec::new();
    compare_result(&mut report, &case);
    assert!(report.is_empty(), "result mismatch: {report:?}");
}

#[test]
fn slicedata_load_all_plates_per_plate_fallback_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("all-plates-fallback");
    let saved = fs::read(repo_root().join(TWO_OBJECTS)).unwrap();
    let mut entries = export_all_plate_caches(&runner, &root, &saved);
    let first_plate_entry = entries
        .iter_mut()
        .find(|(plate, _, _)| *plate == 1)
        .unwrap();
    let hash = &mut first_plate_entry.2["layers"][0]["layer_regions"][0]["config_hash"];
    *hash = Value::from(hash.as_u64().unwrap() + 1);

    let plain_cwd = root.join("plain");
    fs::write(plain_cwd.join("saved.3mf"), &saved).unwrap();
    let plain = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &plain_cwd,
        &[
            "--debug",
            "0",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "saved.3mf",
        ],
    );
    assert!(
        plain.status.success(),
        "plain Ares failed: {}",
        combined(&plain)
    );

    let case = root.join("fallback");
    for side in ["native", "ares"] {
        write_all_caches(&case.join(side), &saved, &entries);
    }
    let args = [
        "--debug",
        "2",
        "--logfile",
        "slice.log",
        "--load-slicedata",
        "cache",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &case.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case.join("ares"),
        &args,
    );
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native: {}",
        combined(&native)
    );
    assert_eq!(ares.status.code(), Some(0), "Ares: {}", combined(&ares));
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(files(&case.join("ares")), files(&case.join("native")));
    let p1_native = normalized(
        &fs::read(case.join("native/out/plate_1.gcode")).unwrap(),
        "OrcaSlicer",
    );
    let p1_ares = normalized(
        &fs::read(case.join("ares/out/plate_1.gcode")).unwrap(),
        "Ares",
    );
    let p1_plain = normalized(
        &fs::read(plain_cwd.join("out/plate_1.gcode")).unwrap(),
        "Ares",
    );
    assert_eq!(p1_native, p1_plain, "plate 1 did not fall back in Native");
    assert_eq!(p1_ares, p1_native, "plate 1 fallback differs at {case:?}");

    let p2_native = normalized(
        &fs::read(case.join("native/out/plate_2.gcode")).unwrap(),
        "OrcaSlicer",
    );
    let p2_ares = normalized(
        &fs::read(case.join("ares/out/plate_2.gcode")).unwrap(),
        "Ares",
    );
    let p2_plain = normalized(
        &fs::read(plain_cwd.join("out/plate_2.gcode")).unwrap(),
        "Ares",
    );
    assert_ne!(p2_native, p2_plain, "plate 2 cache had no effect in Native");
    assert_eq!(
        p2_ares, p2_native,
        "plate 2 cached G-code differs at {case:?}"
    );

    let native_log = fs::read_to_string(case.join("native/slice.log")).unwrap();
    let ares_log = fs::read_to_string(case.join("ares/slice.log")).unwrap();
    for line in [
        "plate 1: load Slicing data error, ret=-56",
        "plate 1: switch normal slicing",
    ] {
        assert!(
            native_log.contains(line),
            "Native log missing {line:?}: {native_log}"
        );
        assert!(
            ares_log.contains(line),
            "Ares log missing {line:?}: {ares_log}"
        );
    }
    let mut report = Vec::new();
    compare_result(&mut report, &case);
    assert!(report.is_empty(), "result mismatch: {report:?}");
}
