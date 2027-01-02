use std::{fs, io::Cursor, path::Path, process::Command};

use ares_core::{ConfigOverrides, LayerHeightProfileEdit, PlaterSession};
use serde_json::{Value, json};
use zip::ZipArchive;

use crate::runner::{OrcaRunner, stages};

use super::adaptive::replace_members;

const SOURCE: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/tree-support-dome.3mf");
const DETAIL: &str = "Variable layer height is not supported with Organic supports.";

#[test]
fn adaptive_layer_profile_rejects_default_tree_support() {
    compare("default", true, true, true);
}

#[test]
fn adaptive_layer_profile_rejects_explicit_organic_tree_support() {
    compare("organic", true, true, true);
}

#[test]
fn adaptive_layer_profile_allows_hybrid_tree_support() {
    compare("tree_hybrid", true, true, false);
}

#[test]
fn fixed_layer_profile_allows_organic_tree_support() {
    compare("organic", false, true, false);
}

#[test]
fn adaptive_layer_profile_allows_inactive_organic_tree_support() {
    compare("organic", true, false, false);
}

fn project(style: &str, adaptive: bool, support: bool) -> Vec<u8> {
    const SETTINGS: &str = "Metadata/project_settings.config";
    let mut archive = ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut settings: Value = serde_json::from_reader(archive.by_name(SETTINGS).unwrap()).unwrap();
    assert_eq!(settings["support_type"], "tree(auto)");
    settings["support_style"] = json!(style);
    settings["enable_support"] = json!(if support { "1" } else { "0" });
    let input = replace_members(SOURCE, &[(SETTINGS, settings.to_string())]);
    let mut session = PlaterSession::load(input).unwrap();
    let overrides = ConfigOverrides::default();
    if adaptive {
        let profile = session
            .edit_layer_height_profile(
                0,
                LayerHeightProfileEdit::Adaptive { quality: 0.15 },
                &overrides,
            )
            .unwrap();
        let mut heights = profile.profile.iter().skip(5).step_by(2);
        let first = heights.next().unwrap();
        assert!(heights.any(|height| height != first));
    }
    session.save_project(&overrides).unwrap()
}

fn compare(style: &str, adaptive: bool, support: bool, rejects: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("tree support validation requires Native OrcaSlicer");
        return;
    };
    let work = runner
        .work_dir()
        .join(format!("tree-layer-profile-{style}-{adaptive}-{support}"));
    let native_dir = work.join("native");
    let ares_dir = work.join("ares");
    fs::create_dir_all(&native_dir).unwrap();
    fs::create_dir_all(&ares_dir).unwrap();
    let input = work.join("input.3mf");
    fs::write(&input, project(style, adaptive, support)).unwrap();
    let args = |out: &Path| {
        [
            "--debug",
            "0",
            "--no-check",
            "--slice",
            "1",
            "--outputdir",
            out.to_str().unwrap(),
            input.to_str().unwrap(),
        ]
        .map(str::to_owned)
    };
    let native = stages::run_live(runner.bin(), args(&native_dir), stages::Stage::Slice, &work);
    if rejects {
        let native = native.unwrap_err().captured.unwrap();
        assert_eq!(native.code, Some(205), "{work:?}");
        assert_rejected(&native_dir, &native.stderr);
    } else {
        native.unwrap();
    }

    let actual = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&work)
        .args(args(&ares_dir))
        .output()
        .unwrap();
    fs::write(ares_dir.join("stdout"), &actual.stdout).unwrap();
    fs::write(ares_dir.join("stderr"), &actual.stderr).unwrap();
    fs::write(
        ares_dir.join("exit"),
        format!("{:?}\n", actual.status.code()),
    )
    .unwrap();
    assert_eq!(
        actual.status.code(),
        Some(if rejects { 205 } else { 0 }),
        "{work:?}"
    );
    if rejects {
        assert_rejected(&ares_dir, &actual.stderr);
    } else {
        let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();
        let ares = fs::read(ares_dir.join("plate_1.gcode")).unwrap();
        let text = std::str::from_utf8(&native).unwrap();
        for marker in ["; FEATURE: Support", "; FEATURE: Support interface"] {
            assert_eq!(
                text.lines().any(|line| line == marker),
                support,
                "{marker}; {work:?}"
            );
        }
        crate::golden::compare_ordered_bytes_generator_only(&native, &ares)
            .unwrap_or_else(|error| panic!("{error}; {work:?}"));
    }
}

fn assert_rejected(out: &Path, stderr: &[u8]) {
    assert!(
        std::str::from_utf8(stderr)
            .unwrap()
            .lines()
            .any(|line| line == DETAIL),
        "{out:?}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -51, "{out:?}");
    assert_eq!(report["error_string"], DETAIL, "{out:?}");
    assert!(
        fs::read_dir(out).unwrap().all(|entry| entry
            .unwrap()
            .path()
            .extension()
            .is_none_or(|ext| ext != "gcode")),
        "{out:?}"
    );
}
