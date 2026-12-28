//! Loaded presets on Bambu/Orca-family plain 3MF inputs and saved projects.
use std::fs;
use std::path::Path;

use md5::{Digest, Md5};

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, zip_members, zip_write};
use crate::{
    load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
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

const BBL_PLAIN_FIXTURES: [&str; 4] = [
    "bambu-boundary-absent.3mf",
    "tagged-orca-absent.3mf",
    "bambu-future-format.3mf",
    "bambu-versioned-components.3mf",
];

fn bbl_presets() -> (String, String) {
    let presets = repo_root().join("tests/parity/arachne");
    (
        format!(
            "{};{}",
            presets.join("machine.json").display(),
            presets.join("process.json").display()
        ),
        presets.join("filament.json").display().to_string(),
    )
}

#[test]
fn bbl_plain_loaded_presets_slice_and_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-loaded-presets");
    for fixture in ["bambu-boundary-absent.3mf", "tagged-orca-absent.3mf"] {
        for (label, slice, extra) in [
            ("arrange", "0", &["--arrange", "1"][..]),
            ("ensure", "0", &["--arrange", "1", "--ensure-on-bed"][..]),
            ("plate1", "1", &["--arrange", "1"][..]),
        ] {
            check_bbl_slice(&runner, &root, fixture, (label, slice, extra));
        }
    }
}

fn check_bbl_slice(
    runner: &OrcaRunner,
    root: &Path,
    fixture: &str,
    (label, slice, extra): (&str, &str, &[&str]),
) {
    let (settings, filament) = bbl_presets();
    let input = fs::read(
        repo_root()
            .join("tests/parity/three-mf-geometry-import")
            .join(fixture),
    )
    .unwrap();
    let base = root.join(format!("{fixture}-{label}"));
    let mut argv = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        slice,
    ];
    argv.extend(extra);
    argv.extend(["--export-3mf", "out.3mf", "input.3mf"]);
    let files: &[(&str, &[u8])] = &[("input.3mf", input.as_slice())];
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native {fixture} {label}: {}",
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
        "Ares {fixture} {label}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {fixture} {label}"
    );
    compare_archive_members(
        &normalized_archive(&native_dir.join("out.3mf")),
        &normalized_archive(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
}

#[test]
fn bbl_plain_loaded_presets_empty_first_layer_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-empty-first-layer");
    for fixture in ["bambu-future-format.3mf", "bambu-versioned-components.3mf"] {
        for (label, extra) in [("plain", &[][..]), ("arrange", &["--arrange", "1"][..])] {
            check_bbl_slice_result(&runner, &root, fixture, label, extra);
        }
    }
}

fn check_bbl_slice_result(
    runner: &OrcaRunner,
    root: &Path,
    fixture: &str,
    label: &str,
    extra: &[&str],
) {
    let (settings, filament) = bbl_presets();
    let input = fs::read(
        repo_root()
            .join("tests/parity/three-mf-geometry-import")
            .join(fixture),
    )
    .unwrap();
    let base = root.join(format!("{fixture}-{label}"));
    let mut argv = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "0",
    ];
    argv.extend(extra);
    argv.extend(["--export-3mf", "out.3mf", "input.3mf"]);
    let files: &[(&str, &[u8])] = &[("input.3mf", input.as_slice())];
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        !native.status.success(),
        "Native {fixture} {label}: expected refusal"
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
        native.status.code(),
        "exit differs for {fixture} {label}: Native {:?}, Ares {:?}",
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {fixture} {label}"
    );
    assert_eq!(
        ares_dir.join("out.3mf").exists(),
        native_dir.join("out.3mf").exists(),
        "out.3mf presence differs for {fixture} {label}"
    );
}

#[test]
fn bbl_saved_project_loaded_presets_slice_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-saved-presets");
    let (settings, filament) = bbl_presets();
    let source = fs::read(repo_root().join("tests/parity/h2c-startup-hotend.3mf")).unwrap();
    let mut members = zip_members(&source);
    for (name, bytes) in &mut members {
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes.clone()).unwrap();
            *bytes = text.replace("1 115.4 160 5", "1 115.4 160 0").into_bytes();
        }
        if name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let start = text.find("  <plate>").unwrap();
            let end = text.find("  </plate>").unwrap() + "  </plate>\n".len();
            *bytes = format!("{}{}", &text[..start], &text[end..]).into_bytes();
        }
    }
    let saved = zip_write(&members);
    let filename = "saved.3mf";
    let argv = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--arrange",
        "0",
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        filename,
    ];
    let files: &[(&str, &[u8])] = &[(filename, saved.as_slice())];
    let base = root.join("slice");
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native saved slice: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares saved slice: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for saved project"
    );
    compare_archive_members(
        &normalized_archive(&native_dir.join("out.3mf")),
        &normalized_archive(&ares_dir.join("out.3mf")),
        &ares_dir.join("out.3mf"),
    );
}

#[test]
fn bbl_plain_loaded_presets_export_and_info_routes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-other-routes");
    let (settings, filament) = bbl_presets();
    let fixture_dir = repo_root().join("tests/parity/three-mf-geometry-import");
    for fixture in BBL_PLAIN_FIXTURES {
        let input = fs::read(fixture_dir.join(fixture)).unwrap();
        let files: &[(&str, &[u8])] = &[("input.3mf", input.as_slice())];
        for (label, extra) in [
            ("unsliced", &["--export-3mf", "out.3mf"][..]),
            ("info", &["--info"][..]),
        ] {
            let base = root.join(format!("{fixture}-{label}"));
            let mut argv = vec![
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
            ];
            argv.extend(extra);
            argv.push("input.3mf");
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
                "Native {fixture} {label}: {}",
                String::from_utf8_lossy(&native.stderr)
            );
            assert_eq!(
                ares.status.code(),
                native.status.code(),
                "exit differs for {fixture} {label}: {}",
                String::from_utf8_lossy(&ares.stderr)
            );
            if label == "unsliced" {
                compare_archive_members(
                    &archive_members(&native_dir.join("out.3mf")),
                    &archive_members(&ares_dir.join("out.3mf")),
                    &ares_dir.join("out.3mf"),
                );
            } else {
                assert_eq!(
                    String::from_utf8_lossy(&ares.stdout),
                    String::from_utf8_lossy(&native.stdout),
                    "info stdout differs for {fixture}"
                );
            }
            if native_dir.join("result.json").exists() {
                assert_eq!(
                    result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
                    result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
                    "result.json differs for {fixture} {label}"
                );
            }
        }
    }
}

#[test]
fn bbl_plain_loaded_presets_mixed_input_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-mixed-presets");
    let (settings, filament) = bbl_presets();
    let input = fs::read(
        repo_root().join("tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf"),
    )
    .unwrap();
    let stl = fs::read(repo_root().join("tests/parity/stl-export-orient/fresh.stl")).unwrap();
    let argv = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--arrange",
        "1",
        "--slice",
        "0",
        "--export-3mf",
        "out.3mf",
        "input.3mf",
        "extra.stl",
    ];
    let files: &[(&str, &[u8])] = &[
        ("input.3mf", input.as_slice()),
        ("extra.stl", stl.as_slice()),
    ];
    let (native, native_dir) = export(&root, "native", runner.bin(), &argv, files);
    assert!(
        native.status.success(),
        "Native mixed: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &root,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    assert!(
        ares.status.success(),
        "Ares mixed: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for mixed input"
    );
    let native_members = normalized_archive(&native_dir.join("out.3mf"));
    let ares_members = normalized_archive(&ares_dir.join("out.3mf"));
    let gcode = |members: &[(String, Vec<u8>)]| {
        members
            .iter()
            .find(|(name, _)| name.ends_with(".gcode"))
            .map(|(_, bytes)| bytes.clone())
            .unwrap()
    };
    assert_eq!(
        gcode(&native_members),
        gcode(&ares_members),
        "gcode differs for mixed input"
    );
}
