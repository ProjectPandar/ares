#![cfg(unix)]
//! `PartPlate.cpp:8732`: the nozzle-list fallback warning is emitted per plate.

use std::{ffi::OsString, fs, process::Command};

use crate::{
    OrcaRunner, case_support::cli_compatible_expression_group::stage_installed_cli,
    case_support::cli_no_check::run, runner::repo_root,
};

use super::Case;

const BASE: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

const WARNING: &str = "load_nozzle_infos_with_compatibility: building nozzle list from filament map and volume types\n";

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?><config><plate><metadata key="index" value="1"/></plate>"#;
const CUT_PLATE_TWO: &str = r#"<plate><metadata key="index" value="2"/><nozzle id="0" extruder_id="1" nozzle_diameter="0.4" volume_type="Standard"/>"#;
const CUT_BEFORE_TAGS: &str = r#"<plate><metadata key="index" value="2"/>"#;

#[test]
fn damaged_slice_info_never_refuses_and_keeps_parsed_plates() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, members, expected) in [
        ("empty", vec![String::new()], 2usize),
        (
            "cut-mid-plate-two",
            vec![format!("{HEAD}{CUT_PLATE_TWO}")],
            1,
        ),
        (
            "cut-before-tags",
            vec![format!("{HEAD}{CUT_BEFORE_TAGS}")],
            2,
        ),
        ("not-xml", vec!["not xml at all <<<".to_owned()], 2),
        (
            "two-empty-cut",
            vec![String::new(), format!("{HEAD}{CUT_PLATE_TWO}")],
            1,
        ),
        (
            "two-cut-empty",
            vec![format!("{HEAD}{CUT_PLATE_TWO}"), String::new()],
            2,
        ),
    ] {
        let case = Case::new("slice-info-damaged");
        let input = case.root.join("input.3mf");
        rewrite(
            &repo_root().join(BASE),
            &input,
            &members.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let native = run(runner.bin(), &case.root, "native", &argv(&input));
        let ares_bin = stage_installed_cli(&case.root);
        let ares = run(&ares_bin, &case.root, "ares", &argv(&input));
        assert_eq!(
            native.status.code(),
            ares.status.code(),
            "{label}: {:?}",
            case.root
        );
        assert!(
            native.status.success(),
            "{label}: {:?}",
            String::from_utf8_lossy(&native.stderr)
        );
        for (engine, root) in [
            ("native", &case.root.join("native/cwd")),
            ("ares", &case.root.join("ares/cwd")),
        ] {
            let log = fs::read_to_string(root.join("00000.log")).unwrap_or_default();
            assert_eq!(
                log.matches(WARNING).count(),
                expected,
                "{label} {engine}: {log:?}"
            );
        }
    }
}

fn argv(input: &std::path::Path) -> Vec<OsString> {
    vec![
        "--debug".into(),
        "2".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.as_os_str().to_owned(),
    ]
}

fn rewrite(input: &std::path::Path, output: &std::path::Path, members: &[&str]) {
    let python = std::env::var_os("ARES_PYTHON_BIN").unwrap_or_else(|| "python3".into());
    let script = r#"
import sys, warnings, zipfile
warnings.filterwarnings("ignore")
src, dst, *members = sys.argv[1:]
with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
    for item in zin.infolist():
        if item.filename != "Metadata/slice_info.config":
            zout.writestr(item, zin.read(item.filename))
    for content in members:
        zout.writestr("Metadata/slice_info.config", content)
"#;
    let status = Command::new(python)
        .arg("-I")
        .arg("-c")
        .arg(script)
        .arg(input)
        .arg(output)
        .args(members)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn warning_count_follows_plates_with_filament_data() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (source, expected) in [
        ("custom-gcode-overview/two-plates.3mf", 2usize),
        ("planar-cut/distribute-three-objects-two-plates.3mf", 1),
        ("shared-mesh-centering/plate-local.3mf", 2),
    ] {
        let case = Case::new("nozzle-plate");
        let fixture = repo_root().join("tests/parity").join(source);
        let native = run(runner.bin(), &case.root, "native", &argv(&fixture));
        let ares_bin = stage_installed_cli(&case.root);
        let ares = run(&ares_bin, &case.root, "ares", &argv(&fixture));
        assert_eq!(
            native.status.code(),
            ares.status.code(),
            "{source}: {:?}",
            case.root
        );
        for (engine, root) in [
            ("native", &case.root.join("native/cwd")),
            ("ares", &case.root.join("ares/cwd")),
        ] {
            let log = std::fs::read_to_string(root.join("00000.log")).unwrap_or_default();
            assert_eq!(
                log.matches(WARNING).count(),
                expected,
                "{source} {engine}: {log:?}"
            );
        }
    }
}
