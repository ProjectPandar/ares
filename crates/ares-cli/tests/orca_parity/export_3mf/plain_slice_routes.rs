//! Plain 3MF `--slice 0 --export-3mf` with loaded system presets and no
//! embedded project settings.
use std::fs;
use std::path::Path;

use md5::{Digest, Md5};

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, plain, plain_b, presets, zip_members, zip_write};
use crate::{
    load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

#[test]
fn plain_slice_zero_export_without_outputdir_keeps_gcode_in_archive() {
    for (label, input) in fixtures() {
        check(label, &input, false);
    }
}

#[test]
fn plain_slice_zero_export_with_outputdir_writes_loose_gcode() {
    for (label, input) in fixtures() {
        check(label, &input, true);
    }
}

fn fixtures() -> [(&'static str, Vec<u8>); 3] {
    [
        ("tagless-plain", plain()),
        ("published-plain", published_plain()),
        (
            "prusa-plain",
            fs::read(repo_root().join("tests/parity/three-mf-geometry-import/prusa-absent.3mf"))
                .unwrap(),
        ),
    ]
}

fn published_plain() -> Vec<u8> {
    let mut members = zip_members(&plain());
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes.clone()).unwrap();
            *bytes = text
                .replacen(
                    "<resources>",
                    r#"<metadata name="orca_published">1</metadata><resources>"#,
                    1,
                )
                .into_bytes();
        }
    }
    zip_write(&members)
}

fn check(label: &str, input: &[u8], outputdir: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("plain-slice-routes");
    let (settings, filament) = presets(&root);
    let mut argv = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "0",
    ];
    if outputdir {
        argv.extend(["--outputdir", "."]);
    }
    argv.extend(["--export-3mf", "out.3mf", "plain.3mf"]);
    let files: &[(&str, &[u8])] = &[("plain.3mf", input)];
    let base = root
        .join(if outputdir {
            "outputdir"
        } else {
            "archive-only"
        })
        .join(label);
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native {label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares {label}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {label}"
    );
    let native_gcode = native_dir.join("plate_1.gcode");
    let ares_gcode = ares_dir.join("plate_1.gcode");
    assert_eq!(
        native_gcode.exists(),
        outputdir,
        "Native loose gcode presence for {label}"
    );
    assert_eq!(
        ares_gcode.exists(),
        native_gcode.exists(),
        "loose gcode presence differs for {label}"
    );
    if outputdir {
        assert_eq!(
            banner_normalized(&fs::read(&ares_gcode).unwrap()),
            banner_normalized(&fs::read(&native_gcode).unwrap()),
            "loose gcode differs for {label}"
        );
    }
    let native_archive = native_dir.join("out.3mf");
    let ares_archive = ares_dir.join("out.3mf");
    compare_archive_members(
        &normalized_archive(&native_archive),
        &normalized_archive(&ares_archive),
        &ares_archive,
    );
}

pub(super) fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| banner_normalized(bytes))
        .unwrap();
    let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
    for (name, bytes) in &mut members {
        if name.ends_with(".gcode") {
            *bytes = gcode.clone();
        } else if name.ends_with(".gcode.md5") {
            *bytes = digest.clone();
        }
    }
    members
}

#[test]
fn plain_slice_arrange_disabled_omits_plate_membership_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut process_config: serde_json::Value =
        serde_json::from_slice(&fs::read(fixtures.join("process.json")).unwrap()).unwrap();
    process_config["resolution"] = serde_json::json!("0.012");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process_config).unwrap()).unwrap();
    let settings = format!(
        "{};{}",
        fixtures.join("machine.json").display(),
        process_path.display()
    );
    let filament = fixtures.join("filament.json").display().to_string();
    let input = plain_b();
    for selector in ["0", "1"] {
        let case = format!("plain-arrange-disabled-slice-{selector}");
        let base = root.join(&case);
        let argv = [
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "--slice",
            selector,
            "--arrange",
            "0",
            "--export-3mf",
            "out.3mf",
            "model.3mf",
        ];
        let files: &[(&str, &[u8])] = &[("model.3mf", &input)];
        let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
        let (ares, ares_dir) = export(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert!(
            native.status.success(),
            "Native {case}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {case}"
        );
        compare_archive_members(
            &normalized_archive(&native_dir.join("out.3mf")),
            &normalized_archive(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
    }
}

#[test]
fn plain_negative_slice_is_invalid_parameters_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let input = plain_b();
    let files: &[(&str, &[u8])] = &[("model.3mf", &input)];
    let base = root.join("plain-negative-slice");
    let argv = [
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
        "--slice",
        "-1",
        "--export-3mf",
        "out.3mf",
        "model.3mf",
    ];
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(native.status.code(), Some(254));
    assert_eq!(ares.status.code(), Some(254));
    assert!(!native_dir.join("out.3mf").exists());
    assert!(!ares_dir.join("out.3mf").exists());
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for negative slice"
    );
}

#[test]
fn plain_two_objects_arranged_lazy_backup_ids_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("plain-two-arranged");
    fs::create_dir_all(&root).unwrap();
    let mut members = zip_members(
        &fs::read(repo_root().join("tests/parity/export-stl-plain-raw/multi.3mf")).unwrap(),
    );
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes.clone()).unwrap();
            *bytes = text
                .replacen(
                    "<resources>",
                    r#"<metadata name="Application">BambuStudio-2.4.0</metadata><resources>"#,
                    1,
                )
                .into_bytes();
        }
    }
    let input = zip_write(&members);
    let (settings, filament) = presets(&root);
    let argv = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "0",
        "--arrange",
        "1",
        "--export-3mf",
        "out.3mf",
        "model.3mf",
    ];
    let base = root.join("case");
    let files: &[(&str, &[u8])] = &[("model.3mf", &input)];
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native arranged export: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares arranged export: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for arranged export"
    );
    compare_archive_members(
        &normalized_archive(&native_dir.join("out.3mf")),
        &normalized_archive(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
}

#[test]
fn sparse_input_failure_projects_keep_native_filament_ids_on_export() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("plain-sparse-export");
    let (settings, filament) = presets(&root);
    for name in [
        "print-volume-circle-sparse-input-read-failure.3mf",
        "print-volume-circle-sparse-no-brim-input-read-failure.3mf",
    ] {
        let input = fs::read(repo_root().join("tests/parity/validation").join(name)).unwrap();
        let base = root.join(name);
        let argv = [
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "--export-3mf",
            "out.3mf",
            "in.3mf",
        ];
        let files: &[(&str, &[u8])] = &[("in.3mf", &input)];
        let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
        let (ares, ares_dir) = export(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert_eq!(
            native.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert_eq!(
            ares.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        compare_archive_members(
            &archive_members(&native_dir.join("out.3mf")),
            &archive_members(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
    }
}
