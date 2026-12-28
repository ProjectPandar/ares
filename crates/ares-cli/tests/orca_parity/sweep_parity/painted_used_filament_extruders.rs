//! Model.cpp:2682-2743, Print.cpp:689-805: painted facet states, volume base
//! extruders, and height-range extruders feed the used-filament set.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::{compare_slice, normal_gcode, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn strict_compare(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    compare_slice(runner, root, argv);
}

fn compare_slice_without_native_log(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(native.status.code(), Some(0), "Native failed at {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let mut native_files = inventory(&root.join("native/cwd"));
    let mut ares_files = inventory(&root.join("ares/cwd"));
    native_files.retain(|name| name != "00000.log");
    ares_files.retain(|name| name != "00000.log");
    assert_eq!(ares_files, native_files, "inventory differs at {root:?}");
    let native_report = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares_report = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    assert_eq!(
        normal_gcode(&root.join("ares/cwd/out/plate_1.gcode")),
        normal_gcode(&root.join("native/cwd/out/plate_1.gcode")),
        "complete G-code differs at {root:?}"
    );
}

fn patch_project_settings(base: &[u8], pairs: &[(&str, serde_json::Value)]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                patch_config(&mut data, pairs);
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn patch_config(data: &mut Vec<u8>, pairs: &[(&str, serde_json::Value)]) {
    let mut cfg: serde_json::Value = serde_json::from_slice(data).unwrap();
    let obj = cfg.as_object_mut().unwrap();
    for (key, value) in pairs {
        obj.insert((*key).to_owned(), value.clone());
    }
    *data = serde_json::to_vec_pretty(&cfg).unwrap();
}

fn check_case(label: &str, fixture: &str, pairs: &[(&str, serde_json::Value)]) {
    check_case_with(label, fixture, pairs, strict_compare);
}

fn check_case_with(
    label: &str,
    fixture: &str,
    pairs: &[(&str, serde_json::Value)],
    compare: fn(&OrcaRunner, &Path, &[OsString]),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("painted-used-filament-{label}-"));
    let base = fs::read(repo_root().join(fixture)).unwrap();
    let input = root.join("input.3mf");
    fs::write(&input, patch_project_settings(&base, pairs)).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare(&runner, &root, &argv);
}

#[test]
fn pshared_painted_prime_tower_matches_native() {
    check_case(
        "pshared-tower",
        "tests/parity/saved-painted/pshared.3mf",
        &[("enable_prime_tower", serde_json::json!("1"))],
    );
}

#[test]
fn pshared_painted_by_object_matches_native() {
    check_case(
        "pshared-by-object",
        "tests/parity/saved-painted/pshared.3mf",
        &[("print_sequence", serde_json::json!("by object"))],
    );
}

#[test]
fn clone_painted_prime_tower_matches_native() {
    check_case_with(
        "clone-tower",
        "tests/parity/planar-cut/clone-painted.3mf",
        &[("enable_prime_tower", serde_json::json!("1"))],
        compare_slice_without_native_log,
    );
}

#[test]
fn clone_painted_by_object_matches_native() {
    check_case_with(
        "clone-by-object",
        "tests/parity/planar-cut/clone-painted.3mf",
        &[("print_sequence", serde_json::json!("by object"))],
        compare_slice_without_native_log,
    );
}

#[test]
fn painted_gradient_by_object_matches_native() {
    check_case(
        "gradient-by-object",
        "tests/parity/mixed-filament-runtime/painted-gradient.3mf",
        &[("print_sequence", serde_json::json!("by object"))],
    );
}
