use std::{fs, path::Path};

use serde_json::Value;

use super::{
    STL, archive_members, ares_bin, args, artifacts_dir, compare_members, invoke, presets,
};
use crate::{
    OrcaRunner, case_support::cli_inventory, golden::first_difference,
    load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
};

#[test]
fn cli_export_3mf_unsliced_stl_auto_orient_accepts_native_cases() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("fresh.stl");
    fs::write(&model, STL).unwrap();
    let (settings, filament) = presets(&root);
    let files = Some((settings.as_str(), filament.as_str()));
    let cases = [
        (
            "sliced",
            args(Some("1"), Some("0"), files, &["--slice", "0"], &[&model]),
            true,
        ),
        (
            "refresh-without-loads",
            args(
                Some("1"),
                Some("0"),
                None,
                &[
                    "--uptodate",
                    "--uptodate-settings",
                    &settings,
                    "--uptodate-filaments",
                    &filament,
                ],
                &[&model],
            ),
            false,
        ),
        (
            "auto",
            args(Some("2"), Some("0"), files, &[], &[&model]),
            false,
        ),
    ];
    for (case, argv, sliced) in cases {
        let native = invoke(runner.bin(), &root, &format!("n-{case}"), &argv);
        let ares = invoke(ares_bin(), &root, &format!("a-{case}"), &argv);
        assert_eq!(native.status.code(), Some(0), "Native {case}: {native:?}");
        assert_eq!(
            ares.status.code(),
            Some(0),
            "Ares {case}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert!(native.stderr.is_empty(), "Native {case}: {native:?}");
        assert!(ares.stderr.is_empty(), "Ares {case}: {ares:?}");
        let native_out = root.join(format!("n-{case}/cwd/out"));
        let ares_out = root.join(format!("a-{case}/cwd/out"));
        assert_eq!(
            cli_inventory(&ares_out),
            cli_inventory(&native_out),
            "{case}"
        );
        let expected = result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap());
        let actual = result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap());
        assert_eq!(actual, expected, "result.json {case}");
        if sliced {
            let native_gcode =
                banner_normalized(&fs::read(native_out.join("plate_1.gcode")).unwrap());
            let ares_gcode = banner_normalized(&fs::read(ares_out.join("plate_1.gcode")).unwrap());
            assert_eq!(ares_gcode, native_gcode, "loose gcode {case}");
            compare_sliced_stl_archive(
                &native_out.join("project.3mf"),
                &ares_out.join("project.3mf"),
                &root.join(case),
            );
        } else {
            let native_members = archive_members(&native_out.join("project.3mf"));
            let ares_members = archive_members(&ares_out.join("project.3mf"));
            compare_members(&native_members, &ares_members, &root.join(case));
        }
    }
}

fn compare_sliced_stl_archive(native: &Path, ares: &Path, path: &Path) {
    let normalized = |archive: &Path| {
        let mut members = archive_members(archive);
        for (name, bytes) in &mut members {
            match name.as_str() {
                "Metadata/plate_1.gcode" => *bytes = banner_normalized(bytes),
                "Metadata/plate_1.gcode.md5" => *bytes = Vec::new(),
                "Metadata/model_settings.config" => {
                    let text = String::from_utf8(bytes.clone()).unwrap();
                    *bytes = strip_model_instance_blocks(&text).into_bytes();
                }
                "Metadata/slice_info.config" => {
                    let text = String::from_utf8(bytes.clone()).unwrap();
                    *bytes = text
                        .lines()
                        .filter(|line| !line.contains("<object identify_id="))
                        .collect::<Vec<_>>()
                        .join("\n")
                        .into_bytes();
                }
                "Metadata/plate_1.json" => *bytes = normalized_plate_json(bytes),
                _ => {}
            }
        }
        members
    };
    let expected = normalized(native);
    let actual = normalized(ares);
    assert_eq!(
        expected.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        actual.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        "{path:?}"
    );
    for ((name, expected), (_, actual)) in expected.iter().zip(&actual) {
        if let Some(diff) = first_difference(expected, actual) {
            panic!("{name} differs in {path:?}: {diff}");
        }
    }
}

fn normalized_plate_json(bytes: &[u8]) -> Vec<u8> {
    let mut json: Value = serde_json::from_slice(bytes).unwrap();
    if let Some(objects) = json["bbox_objects"].as_array_mut() {
        for object in objects {
            object.as_object_mut().unwrap().remove("id");
        }
    }
    serde_json::to_vec(&json).unwrap()
}

fn strip_model_instance_blocks(text: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in text.lines() {
        if line.trim() == "<model_instance>" {
            skipping = true;
            continue;
        }
        if skipping {
            if line.trim() == "</model_instance>" {
                skipping = false;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}
