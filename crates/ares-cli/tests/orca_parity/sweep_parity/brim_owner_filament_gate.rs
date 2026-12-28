//! GCode.cpp:6060-6082 + Brim.cpp:490,526 + Print.cpp:3242-3263,3860-3862:
//! object brim generation follows `printExtruders` and per-extruder
//! bed-exclude volumes gate planar brim emission on the owner filament.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

#[derive(Clone, Copy)]
struct Case {
    flush_extruder: Option<&'static str>,
    flush_key: &'static str,
    shared: bool,
    no_bottom_shells: bool,
}

fn patch_entry(name: &str, data: Vec<u8>, case: Case) -> Vec<u8> {
    if name == "Metadata/project_settings.config" && (case.shared || case.no_bottom_shells) {
        let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
        let obj = cfg.as_object_mut().unwrap();
        if case.shared {
            obj.insert(
                "bed_exclude_volume_mode".to_owned(),
                serde_json::json!("shared"),
            );
        }
        if case.no_bottom_shells {
            obj.insert("bottom_shell_layers".to_owned(), serde_json::json!("0"));
        }
        return serde_json::to_vec_pretty(&cfg).unwrap();
    }
    if name == "Metadata/model_settings.config"
        && let Some(extruder) = case.flush_extruder
    {
        let xml = String::from_utf8(data).unwrap();
        let needle = format!("<metadata key=\"extruder\" value=\"{extruder}\" />");
        let replacement = format!(
            "{needle}\n    <metadata key=\"{}\" value=\"1\" />",
            case.flush_key
        );
        assert!(xml.contains(&needle), "missing {needle}");
        return xml.replacen(&needle, &replacement, 1).into_bytes();
    }
    data
}

fn build_project(case: Case) -> Vec<u8> {
    let base =
        fs::read(repo_root().join("tests/parity/brim-collision-volumes/j1-per-extruder.3mf"))
            .unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let data = patch_entry(&name, data, case);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, case: Case) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("brim-owner-filament-gate-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, build_project(case)).unwrap();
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
fn per_extruder_flush_obj4_matches_native() {
    check_case(
        "per-extruder-flush-obj4",
        Case {
            flush_extruder: Some("2"),
            flush_key: "flush_into_objects",
            shared: false,
            no_bottom_shells: false,
        },
    );
}

#[test]
fn per_extruder_flush_obj2_matches_native() {
    check_case(
        "per-extruder-flush-obj2",
        Case {
            flush_extruder: Some("1"),
            flush_key: "flush_into_objects",
            shared: false,
            no_bottom_shells: false,
        },
    );
}

#[test]
fn shared_mode_flush_obj4_matches_native() {
    check_case(
        "shared-flush-obj4",
        Case {
            flush_extruder: Some("2"),
            flush_key: "flush_into_objects",
            shared: true,
            no_bottom_shells: false,
        },
    );
}

#[test]
fn per_extruder_flush_infill_obj4_waits_for_owner_matches_native() {
    check_case(
        "per-extruder-flush-infill-obj4",
        Case {
            flush_extruder: Some("2"),
            flush_key: "flush_into_infill",
            shared: false,
            no_bottom_shells: true,
        },
    );
}

#[test]
fn shared_mode_flush_infill_obj4_control_matches_native() {
    check_case(
        "shared-flush-infill-obj4",
        Case {
            flush_extruder: Some("2"),
            flush_key: "flush_into_infill",
            shared: true,
            no_bottom_shells: true,
        },
    );
}

#[test]
fn per_extruder_no_flush_control_matches_native() {
    check_case(
        "per-extruder-control",
        Case {
            flush_extruder: None,
            flush_key: "",
            shared: false,
            no_bottom_shells: false,
        },
    );
}
