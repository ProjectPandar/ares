//! GCode.cpp:4043, Format/bbs_3mf.cpp:2433,4635: `[plate_name]` resolves from
//! the active plate's `plater_name` metadata across single-plate and multi-plate
//! slices, including XML-escaped entities.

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

fn patch_model_xml(data: Vec<u8>, names: &[&str]) -> Vec<u8> {
    let mut xml = String::from_utf8(data).unwrap();
    for plate_name in names {
        let needle = if xml.contains("key=\"plater_name\" value=\"\" />") {
            "key=\"plater_name\" value=\"\" />"
        } else {
            "key=\"plater_name\" value=\"\"/>"
        };
        let replacement = format!("key=\"plater_name\" value=\"{plate_name}\"/>");
        assert!(xml.contains(needle), "missing plater_name slot in {xml}");
        xml = xml.replacen(needle, &replacement, 1);
    }
    xml.into_bytes()
}

fn patch_plate_names(base: &[u8], names: &[&str], layer_change_marker: Option<&str>) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "Metadata/model_settings.config" {
            data = patch_model_xml(data, names);
        } else if name == "Metadata/project_settings.config"
            && let Some(marker) = layer_change_marker
        {
            let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
            cfg.as_object_mut().unwrap().insert(
                "layer_change_gcode".to_owned(),
                serde_json::Value::String(marker.to_owned()),
            );
            data = serde_json::to_vec_pretty(&cfg).unwrap();
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file(name, options).unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn compare_all_plates(runner: &OrcaRunner, root: &Path, argv: &[OsString], plate_count: usize) {
    let native = run(runner.bin(), root, "native", argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    for plate in 1..=plate_count {
        let rel = format!("out/plate_{plate}.gcode");
        assert_eq!(
            normal_gcode(&ares_cwd.join(&rel)),
            normal_gcode(&native_cwd.join(&rel)),
            "complete G-code differs for {rel} at {root:?}"
        );
    }
}

fn check_single(label: &str, plate_name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("plate-name-{label}-"));
    let base =
        fs::read(repo_root().join("tests/parity/type2-tower-entry-z/j1-two-tools.3mf")).unwrap();
    let project = patch_plate_names(&base, &[plate_name], None);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn plate_name_single_plate_start_gcode_matches_native() {
    check_single("single", "my_plate");
}

#[test]
fn plate_name_xml_escaped_entities_matches_native() {
    check_single("escaped", "A &amp; B &lt;1&gt;");
}

#[test]
fn plate_name_two_plates_distinct_names_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("plate-name-two-plates-");
    let base =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();
    let project = patch_plate_names(
        &base,
        &["plate_one", "plate_two"],
        Some(";PN name=[plate_name]\n"),
    );
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_all_plates(&runner, &root, &argv, 2);
}

#[test]
fn plate_name_empty_control_matches_native() {
    check_single("empty-control", "");
}
