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

const WITNESS: &str = "tests/parity/support-enforcer-buildplate-only/witness.3mf";

fn normalized_gcode(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .filter(|line| {
            !line.starts_with("; estimated first layer printing time")
                && !line.trim_start().starts_with("M73 ")
        })
        .map(|line| {
            if line.starts_with("; generated by ") {
                "; generated by <native-or-ares>"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn slice_info_plates_without_a_known_index_do_not_attach_by_position() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let filament = r##"<filament id="2" tray_info_idx="GFL99" type="PLA" color="#0000FF" used_m="2.77" used_g="8.27" group_id="0" nozzle_diameter="0.40" volume_type="Standard" used_for_object="true" used_for_support="false"/>"##;
    for (label, info) in [
        (
            "missing-index",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><config><plate>{filament}</plate></config>"#
            ),
        ),
        (
            "first-missing-second-indexed",
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><config><plate>{filament}</plate><plate><metadata key="index" value="1"/>{filament}</plate></config>"#
            ),
        ),
    ] {
        let case = Case::new("slice-info-index");
        let input = case.root.join("input.3mf");
        rewrite(&repo_root().join(WITNESS), &input, &[info.as_str()]);
        let argv = vec![
            "--debug".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            "--repetitions".into(),
            "2".into(),
            "--slice".into(),
            "1".into(),
            input.as_os_str().to_owned(),
        ];
        let native = run(runner.bin(), &case.root, "native", &argv);
        let ares_bin = stage_installed_cli(&case.root);
        let ares = run(&ares_bin, &case.root, "ares", &argv);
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
        let native_cwd = case.root.join("native/cwd");
        let ares_cwd = case.root.join("ares/cwd");
        assert_eq!(
            normalized_gcode(&fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap()),
            normalized_gcode(&fs::read(native_cwd.join("out/plate_1.gcode")).unwrap()),
            "{label}: {:?}",
            case.root
        );
        let warn_case = Case::new("slice-info-index-warn");
        let warn_input = warn_case.root.join("input.3mf");
        fs::copy(&input, &warn_input).unwrap();
        let warn_argv = vec![
            "--debug".into(),
            "2".into(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            warn_input.as_os_str().to_owned(),
        ];
        let native = run(runner.bin(), &warn_case.root, "native", &warn_argv);
        let ares_bin = stage_installed_cli(&warn_case.root);
        let ares = run(&ares_bin, &warn_case.root, "ares", &warn_argv);
        assert_eq!(
            native.status.code(),
            ares.status.code(),
            "{label} warn: {:?}",
            warn_case.root
        );
        assert!(
            native.status.success(),
            "{label} warn: {:?}",
            String::from_utf8_lossy(&native.stderr)
        );
        for (engine, root) in [
            ("native", warn_case.root.join("native/cwd")),
            ("ares", warn_case.root.join("ares/cwd")),
        ] {
            let log = fs::read_to_string(root.join("00000.log")).unwrap_or_default();
            assert_eq!(log.matches(WARNING).count(), 1, "{label} {engine}: {log:?}");
        }
    }
}
