use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::Value;

use super::compare_sliced_archives;
use crate::{
    artifacts,
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const EXTRA_BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const MK4: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const LIMIT_MESSAGE: &str = "Triangle count of single plate exceeds the limit. Please simplify the model and try to upload again.";

#[derive(Clone, Copy)]
enum Expect<'a> {
    Rejected {
        plate: u32,
        log: Option<&'a str>,
        settings: Option<(f64, i32, f64)>,
    },
    Exported {
        plate_index: u32,
        plates: &'a [(u32, u32)],
    },
}

#[test]
fn all_plates_limit_rejects_second_plate_with_prior_settings() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "23", "--slice", "0"],
        Expect::Rejected {
            plate: 2,
            log: Some("plate 2: triangle count 24 exceeds the limit:23"),
            settings: Some((0.20000000298023224, 2, 15.0)),
        },
    );
}

#[test]
fn selected_second_plate_limit_rejects_before_export() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "12", "--slice", "2"],
        Expect::Rejected {
            plate: 2,
            log: Some("plate 2: triangle count 24 exceeds the limit:12"),
            settings: None,
        },
    );
}

#[test]
fn selected_first_plate_limit_rejects_before_export() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "11", "--slice", "1"],
        Expect::Rejected {
            plate: 1,
            log: Some("plate 1: triangle count 12 exceeds the limit:11"),
            settings: None,
        },
    );
}

#[test]
fn single_plate_selected_limit_rejects_before_export() {
    verify(
        MK4,
        &["--mtcpp", "1", "--slice", "1"],
        Expect::Rejected {
            plate: 1,
            log: Some("plate 1: triangle count 696 exceeds the limit:1"),
            settings: None,
        },
    );
}

#[test]
fn all_plates_limit_at_count_exports_both_plates() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "24", "--slice", "0"],
        Expect::Exported {
            plate_index: 0,
            plates: &[(1, 12), (2, 24)],
        },
    );
}

#[test]
fn selected_limit_at_count_exports_selected_plate() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "12", "--slice", "1"],
        Expect::Exported {
            plate_index: 1,
            plates: &[(1, 12)],
        },
    );
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "24", "--slice", "2"],
        Expect::Exported {
            plate_index: 2,
            plates: &[(2, 24)],
        },
    );
    verify(
        MK4,
        &["--mtcpp", "696", "--slice", "1"],
        Expect::Exported {
            plate_index: 1,
            plates: &[(1, 696)],
        },
    );
    verify(
        MK4,
        &["--mtcpp", "1000", "--slice", "1"],
        Expect::Exported {
            plate_index: 1,
            plates: &[(1, 696)],
        },
    );
}

#[test]
fn zero_and_omitted_limits_export_all_plates() {
    for flags in [&["--mtcpp", "0", "--slice", "0"][..], &["--slice", "0"][..]] {
        verify(
            &two_plates_with_extra_cube(),
            flags,
            Expect::Exported {
                plate_index: 0,
                plates: &[(1, 12), (2, 24)],
            },
        );
    }
}

#[test]
fn limit_after_slice_does_not_apply() {
    for (selection, expected) in [
        ("0", &[(1, 12), (2, 24)][..]),
        ("1", &[(1, 12)][..]),
        ("2", &[(2, 24)][..]),
    ] {
        let plate_index = selection.parse().unwrap();
        verify(
            &two_plates_with_extra_cube(),
            &["--slice", selection, "--mtcpp", "1"],
            Expect::Exported {
                plate_index,
                plates: expected,
            },
        );
    }
}

#[test]
fn debug_zero_suppresses_triangle_log() {
    verify(
        &two_plates_with_extra_cube(),
        &["--debug", "0", "--mtcpp", "23", "--slice", "0"],
        Expect::Rejected {
            plate: 2,
            log: None,
            settings: Some((0.20000000298023224, 2, 15.0)),
        },
    );
}

fn verify(input: &[u8], flags: &[&str], expect: Expect<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-export-triangle-limit-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source_path = root.join("project.3mf");
    fs::write(&source_path, input).unwrap();
    let save_args = [
        OsString::from("--export-3mf"),
        OsString::from("saved.3mf"),
        source_path.into_os_string(),
    ];
    let saved = run(runner.bin(), &root, "resave", &save_args);
    assert!(saved.status.success(), "{root:?}: {saved:?}");
    let input_path = root.join("resave/cwd/saved.3mf");
    let saved_input = fs::read(&input_path).unwrap();
    let mut argv: Vec<OsString> = flags.iter().map(OsString::from).collect();
    argv.extend([
        OsString::from("--export-3mf"),
        OsString::from("exported.3mf"),
        input_path.clone().into_os_string(),
    ]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let rejected = matches!(expect, Expect::Rejected { .. });
    let expected_code = if rejected { 197 } else { 0 };
    assert_eq!(
        native.status.code(),
        Some(expected_code),
        "{root:?}: {native:?}"
    );
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert!(native.stderr.is_empty(), "{root:?}");
    if rejected {
        assert_eq!(
            native.stdout, b"run found error, return -59, exit...\n",
            "{root:?}"
        );
    } else {
        assert!(native.stdout.is_empty(), "{root:?}");
    }

    let debug_zero = flags
        .windows(2)
        .any(|pair| pair[0] == "--debug" && pair[1] == "0");
    if rejected {
        let mut expected_inventory = vec!["out/".to_owned(), "result.json".to_owned()];
        if !debug_zero {
            expected_inventory.push("00000.log".to_owned());
        }
        expected_inventory.sort_unstable();
        assert_eq!(inventory(&native_cwd), expected_inventory, "{root:?}");
        assert_eq!(inventory(&ares_cwd), expected_inventory, "{root:?}");
    } else {
        for cwd in [&native_cwd, &ares_cwd] {
            let inventory: Vec<_> = inventory(cwd)
                .into_iter()
                .filter(|entry| entry != "00000.log")
                .collect();
            assert_eq!(
                inventory,
                ["exported.3mf", "out/", "result.json"],
                "{root:?}"
            );
        }
    }
    assert_eq!(fs::read(&input_path).unwrap(), saved_input, "{root:?}");

    let native_report = fs::read(native_cwd.join("result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&native_report),
        result_comparison_bytes(&ares_report),
        "{root:?}"
    );
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    match expect {
        Expect::Rejected {
            plate,
            log,
            settings,
        } => {
            assert_eq!(report["return_code"], -59, "{root:?}");
            assert_eq!(report["plate_index"], plate, "{root:?}");
            assert_eq!(report["error_string"], LIMIT_MESSAGE, "{root:?}");
            assert!(report.get("sliced_plates").is_none(), "{root:?}");
            let (layer_height, wall_loops, density) = settings.unwrap_or((0.0, 0, 0.0));
            assert_eq!(
                report["layer_height"].as_f64(),
                Some(layer_height),
                "{root:?}"
            );
            assert_eq!(
                report["wall_loops"].as_i64(),
                Some(wall_loops.into()),
                "{root:?}"
            );
            assert_eq!(
                report["sparse_infill_density"].as_f64(),
                Some(density),
                "{root:?}"
            );
            let native_log = fs::read(native_cwd.join("00000.log")).ok();
            let ares_log = fs::read(ares_cwd.join("00000.log")).ok();
            assert_eq!(ares_log, native_log, "{root:?}");
            match log {
                Some(line) => {
                    let bytes = native_log.as_deref().unwrap_or_default();
                    let text = String::from_utf8_lossy(bytes);
                    assert_eq!(
                        text.lines().filter(|candidate| *candidate == line).count(),
                        1,
                        "{root:?}"
                    );
                    assert_eq!(
                        text.lines()
                            .filter(|candidate| candidate.contains("triangle count"))
                            .count(),
                        1,
                        "{root:?}"
                    );
                }
                None => {
                    for bytes in [native_log, ares_log].into_iter().flatten() {
                        assert!(
                            !String::from_utf8_lossy(&bytes).contains("triangle count"),
                            "{root:?}"
                        );
                    }
                }
            }
        }
        Expect::Exported {
            plate_index,
            plates,
        } => {
            assert_eq!(report["return_code"], 0, "{root:?}");
            assert_eq!(report["error_string"], "Success.", "{root:?}");
            assert_eq!(report["plate_index"], plate_index, "{root:?}");
            let entries = report["sliced_plates"].as_array().unwrap();
            assert_eq!(entries.len(), plates.len(), "{root:?}");
            for (entry, (id, count)) in entries.iter().zip(plates) {
                assert_eq!(entry["id"], *id, "{root:?}");
                assert_eq!(entry["triangle_count"], *count, "{root:?}");
            }
            compare_sliced_archives(
                &native_cwd.join("exported.3mf"),
                &ares_cwd.join("exported.3mf"),
            );
            for cwd in [&native_cwd, &ares_cwd] {
                if let Ok(bytes) = fs::read(cwd.join("00000.log")) {
                    assert!(
                        !String::from_utf8_lossy(&bytes).contains("triangle count"),
                        "{root:?}"
                    );
                }
            }
        }
    }
}

fn two_plates_with_extra_cube() -> Vec<u8> {
    const BUILD_ITEM: &str = r#"  <item objectid="3" p:UUID="00000004-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 374 110 5" printable="1" auto_drop="1"/>"#;
    const INSTANCE: &str = r#"    <model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="15"/>
    </model_instance>"#;
    let mut source = zip::ZipArchive::new(Cursor::new(EXTRA_BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let (old, extra) = match entry.name() {
            "3D/3dmodel.model" => (
                BUILD_ITEM,
                BUILD_ITEM
                    .replace("00000004-", "00000005-")
                    .replace("374 110 5", "404 110 5"),
            ),
            "Metadata/model_settings.config" => (
                INSTANCE,
                INSTANCE
                    .replace(
                        r#"key="instance_id" value="0""#,
                        r#"key="instance_id" value="1""#,
                    )
                    .replace(
                        r#"key="identify_id" value="15""#,
                        r#"key="identify_id" value="16""#,
                    ),
            ),
            _ => {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
        };
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        assert_eq!(xml.matches(old).count(), 1);
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(xml.replace(old, &format!("{old}\n{extra}")).as_bytes())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}
