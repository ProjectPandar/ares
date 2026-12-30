#![cfg(target_os = "linux")]
//! Extra loaded filament slot parity from the seed-20270101 run (TODO 768).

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
                (embedded, files),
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
                (embedded, files),
            );
        }
    }
}

fn compare_extra_slot_export(case: Case<'_>, extra_slot: bool, counts: (usize, usize)) {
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
        assert!(
            known_native_signal(counts, &case.label),
            "{}: native signal outside the known table {counts:?}; {root:?}",
            case.label
        );
        assert_eq!(
            ares.code,
            Some(if case.label.ends_with("slice") {
                195
            } else {
                0
            }),
            "{}: ares exit for native signal; {root:?}",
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

fn compare_extra_slot_slice(case: Case<'_>, extra_slot: bool, counts: (usize, usize)) {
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
        assert!(
            known_native_signal(counts, &case.label),
            "{}: native signal outside the known table {counts:?}; {root:?}",
            case.label
        );
        assert_eq!(
            ares.code,
            Some(if case.label.ends_with("slice") {
                195
            } else {
                0
            }),
            "{}: ares exit for native signal; {root:?}",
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
                assert_eq!(
                    gcode_lines(&ares.files[path]),
                    gcode_lines(bytes),
                    "{}: {path}; {root:?}",
                    case.label
                );
            } else if path.ends_with(".log") {
                let ares_log = ares.files.get(path).map_or(&[][..], Vec::as_slice);
                assert_eq!(
                    log_lines(ares_log),
                    log_lines(bytes),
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

fn gcode_lines(data: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(data)
        .lines()
        .filter(|line| {
            !line.starts_with("; generated by ") && !line.starts_with("; filament_self_index = ")
        })
        .map(str::to_owned)
        .collect()
}

fn log_lines(data: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(data)
        .lines()
        .filter(|line| !line.contains("get_config_index, Line "))
        .map(str::to_owned)
        .collect()
}

fn known_native_signal((embedded, files): (usize, usize), label: &str) -> bool {
    // Table: embedded=2, files=3, seeded lane, both export and slice.
    std::env::var("ARES_PARITY_LANE").ok().as_deref() == Some("seeded")
        && embedded == 2
        && files == 3
        && (label.ends_with("export") || label.ends_with("slice"))
}
