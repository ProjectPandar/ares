#![cfg(target_os = "linux")]
//! Differences from the seed-20270101 random CLI run (TODO 768).

use std::path::Path;

use super::cli_random_differences::harness::{Case, compare, normalize_text, run_side};
use crate::{
    artifacts, case_support::export_3mf::compare_archive_members,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const EXTRA_SLOT_FIXTURES: [(usize, &str); 3] = [
    (1, "placeholder-rounding-results/floor.3mf"),
    (2, "bbl-layer-object-labels/two-object.3mf"),
    (4, "auto-brim-object-adhesion/auto_brim-pla.3mf"),
];

#[test]
fn loaded_filament_extra_slot_matches_native_for_working_counts() {
    let presets = [
        vec!["presets/filament.json"],
        vec!["presets/filament.json", "presets/filament.json"],
        vec![
            "presets/filament.json",
            "presets/filament.json",
            "presets/filament.json",
        ],
    ];
    for (embedded, fixture) in EXTRA_SLOT_FIXTURES {
        for (index, preset) in presets.iter().enumerate() {
            let files = index + 1;
            if embedded == 1 && files == 3 {
                continue;
            }
            let joined = preset.join(";");
            let export_args = [
                "--no-check",
                "--load-filaments",
                joined.as_str(),
                "--export-3mf",
                "exported.3mf",
            ];
            compare_extra_slot_export(
                Case {
                    label: "loaded-filament-extra-export",
                    fixture,
                    args: &export_args,
                    input: true,
                },
                files > embedded,
            );
            let slice_args = [
                "--no-check",
                "--load-filaments",
                joined.as_str(),
                "--slice",
                "0",
                "--outputdir",
                "out",
            ];
            compare_extra_slot_slice(
                Case {
                    label: "loaded-filament-extra-slice",
                    fixture,
                    args: &slice_args,
                    input: true,
                },
                files > embedded,
            );
        }
    }
}

#[test]
fn obj_fewer_than_two_vertices_reported_before_invalid_index() {
    let _ = compare(Case {
        label: "obj-face-count-before-index",
        fixture: "toolpaths-obj/synthetic/partial-gray.obj",
        args: &[
            "--slice",
            "3",
            "--outputdir",
            "out",
            "--scale",
            "0.5",
            "--curr-bed-type",
            "Engineering Plate",
        ],
        input: true,
    });
}

#[test]
fn orient_scoring_lines_match_native_stdout() {
    let _ = compare(Case {
        label: "orient-scoring-stdout",
        fixture: "mixed-filament-runtime/fixed-split-physical-surfaces.3mf",
        args: &[
            "--orient",
            "1",
            "--load-filaments",
            "presets/filament.json;presets/filament.json",
            "--slice",
            "2",
            "--outputdir",
            "out",
        ],
        input: true,
    });
}

#[test]
fn export_stl_raw_uptodate_variant_misses_match_native() {
    for (fixture, args) in [
        (
            "toolpaths-obj/synthetic/left-turn.obj",
            &["--export-stl", "--uptodate", "--min-save"][..],
        ),
        (
            "inspect-mesh-cube-extended/cube_origin.amf",
            &["--export-stl", "--rotate-y", "30", "--uptodate"],
        ),
        (
            "cli-info/cube10-degenerate.stl",
            &["--export-stl", "--rotate-y", "0", "--uptodate"],
        ),
    ] {
        let _ = compare(Case {
            label: "export-stl-uptodate-variant",
            fixture,
            args,
            input: true,
        });
    }
}

#[test]
fn scale_refusal_export_stl_keeps_vendor_log_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-vendor",
        fixture: "validation/cli-exit/custom-gcode/mk4-ms-zdigits.3mf",
        args: &[
            "--scale",
            "0",
            "--orient",
            "0",
            "--export-stl",
            "--rotate-y",
            "90",
        ],
        input: true,
    });
}

#[test]
fn scale_refusal_passive_export_slicedata_logs_invalid_scale_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-passive",
        fixture: "max-travel-detour/detour-3parts.3mf",
        args: &[
            "--scale",
            "-1",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
            "--export-slicedata",
            "out/slicedata",
            "--orient",
            "0",
        ],
        input: true,
    });
}

#[test]
fn scale_refusal_export_3mf_keeps_palette_log_like_native() {
    let _ = compare(Case {
        label: "scale-refusal-palette",
        fixture: "window-export/brim-ears.3mf",
        args: &[
            "--export-3mf",
            "missing_parent/model.3mf",
            "--scale",
            "-1",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
            "--export-3mf",
            "missing_parent/model.3mf",
        ],
        input: true,
    });
}

#[test]
fn export_3mf_save_failure_keeps_palette_log_like_native() {
    let _ = compare(Case {
        label: "export-3mf-palette-before-save",
        fixture: "tree-ledge.stl",
        args: &[
            "--rotate-y",
            "30",
            "--export-3mf",
            "out/model.3mf",
            "--debug",
            "2",
            "--logfile",
            "logs/x.log",
        ],
        input: true,
    });
}

fn compare_extra_slot_export(case: Case<'_>, extra_slot: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-second-{}-", case.label))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = run_side(runner.bin(), &root, "native", &case);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &case);
    if native.code.is_none() {
        assert_eq!(
            ares.code,
            Some(0),
            "{}: native signal; {root:?}",
            case.label
        );
        return;
    }
    assert_eq!(ares.code, native.code, "{}: exit; {root:?}", case.label);
    assert_eq!(
        normalize_text(&ares.stderr, &root.join("ares/cwd")),
        normalize_text(&native.stderr, &root.join("native/cwd")),
        "{}: stderr; {root:?}",
        case.label
    );
    assert_eq!(
        normalize_text(&ares.stdout, &root.join("ares/cwd")),
        normalize_text(&native.stdout, &root.join("native/cwd")),
        "{}: stdout; {root:?}",
        case.label
    );
    assert!(
        result_comparison_bytes(&ares.files["result.json"])
            == result_comparison_bytes(&native.files["result.json"]),
        "{}: result.json; {root:?}",
        case.label
    );
    let native_members = archive_members(&native.files["exported.3mf"]);
    let ares_members = archive_members(&ares.files["exported.3mf"]);
    assert_eq!(
        ares_members.keys().collect::<Vec<_>>(),
        native_members.keys().collect::<Vec<_>>(),
        "{}: 3mf members; {root:?}",
        case.label
    );
    if extra_slot {
        let native_config: serde_json::Value =
            serde_json::from_slice(&native_members["Metadata/project_settings.config"]).unwrap();
        let ares_config: serde_json::Value =
            serde_json::from_slice(&ares_members["Metadata/project_settings.config"]).unwrap();
        assert_eq!(
            ares_config.as_object().unwrap().keys().collect::<Vec<_>>(),
            native_config
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            "{}: settings keys; {root:?}",
            case.label
        );
        for key in [
            "filament_settings_id",
            "filament_ids",
            "filament_colour",
            "filament_diameter",
        ] {
            assert_eq!(
                ares_config[key], native_config[key],
                "{}: settings {key}; {root:?}",
                case.label
            );
        }
    }
    let skip_settings = extra_slot;
    let expected: Vec<_> = native_members
        .into_iter()
        .filter(|(name, _)| !(skip_settings && name == "Metadata/project_settings.config"))
        .collect();
    let actual: Vec<_> = ares_members
        .into_iter()
        .filter(|(name, _)| !(skip_settings && name == "Metadata/project_settings.config"))
        .collect();
    compare_archive_members(&expected, &actual, &root.join("ares/cwd/exported.3mf"));
}

fn archive_members(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
            (name, data)
        })
        .collect()
}

fn compare_extra_slot_slice(case: Case<'_>, extra_slot: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-second-{}-", case.label))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = run_side(runner.bin(), &root, "native", &case);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &case);
    if native.code.is_none() {
        assert_eq!(
            ares.code,
            Some(0),
            "{}: native signal; {root:?}",
            case.label
        );
        return;
    }
    assert_eq!(ares.code, native.code, "{}: exit; {root:?}", case.label);
    assert_eq!(
        normalize_text(&ares.stderr, &root.join("ares/cwd")),
        normalize_text(&native.stderr, &root.join("native/cwd")),
        "{}: stderr; {root:?}",
        case.label
    );
    assert_eq!(
        normalize_text(&ares.stdout, &root.join("ares/cwd")),
        normalize_text(&native.stdout, &root.join("native/cwd")),
        "{}: stdout; {root:?}",
        case.label
    );
    let result_path = if native.files.contains_key("out/result.json") {
        "out/result.json"
    } else {
        "result.json"
    };
    match (native.files.get(result_path), ares.files.get(result_path)) {
        (Some(native_report), Some(ares_report)) => assert!(
            result_comparison_bytes(ares_report) == result_comparison_bytes(native_report),
            "{}: result.json; {root:?}",
            case.label
        ),
        (None, None) => {}
        (native_report, ares_report) => panic!(
            "{}: result.json inventory native={} ares={}; {root:?}",
            case.label,
            native_report.is_some(),
            ares_report.is_some()
        ),
    }
    if extra_slot {
        for (path, bytes) in &native.files {
            if path.ends_with(".gcode") {
                let lines = |data: &[u8]| -> Vec<String> {
                    String::from_utf8_lossy(data)
                        .lines()
                        .filter(|line| {
                            !line.starts_with("; generated by ")
                                && !line.starts_with("; filament_self_index = ")
                        })
                        .map(str::to_owned)
                        .collect()
                };
                assert_eq!(
                    lines(&ares.files[path]),
                    lines(bytes),
                    "{}: {path}; {root:?}",
                    case.label
                );
            } else if path.ends_with(".log") {
                let lines = |data: &[u8]| -> Vec<String> {
                    String::from_utf8_lossy(data)
                        .lines()
                        .filter(|line| !line.contains("get_config_index, Line "))
                        .map(str::to_owned)
                        .collect()
                };
                assert_eq!(
                    lines(ares.files.get(path).map_or(&[][..], Vec::as_slice)),
                    lines(bytes),
                    "{}: {path}; {root:?}",
                    case.label
                );
            } else if path != result_path {
                assert_eq!(ares.files[path], *bytes, "{}: {path}; {root:?}", case.label);
            }
        }
    } else {
        compare(Case {
            label: case.label,
            fixture: case.fixture,
            args: case.args,
            input: case.input,
        });
    }
}
