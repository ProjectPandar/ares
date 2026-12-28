//! End-to-end parity for `--load-assemble-list --export-3mf` across 1-plate and
//! 2-plate lists, unsliced and `--slice 0/1/2`
//! (`OrcaSlicer.cpp:823-1097,5375-5606,6389,7340-7405`, `bbs_3mf.cpp:6418`).

use std::{fs, path::PathBuf};

use serde_json::json;

use super::{
    route_harness::{parity_fixture, preset_paths, run_ares, run_native},
    square_stl,
};
use crate::{
    case_support::{
        export_3mf::{archive_members, compare_archive_members},
        export_3mf_sliced::compare_sliced_archives,
    },
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

fn pair_dirs(name: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-list-3mf-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn compare_case(runner: &OrcaRunner, label: &str, list_json: &str, slice: Option<&str>) {
    let (_tmp, n, a) = pair_dirs(label);
    let (settings, filament) = preset_paths();
    for root in [&n, &a] {
        fs::write(root.join("list.json"), list_json).unwrap();
    }
    let mut args = vec!["--debug", "0", "--load-assemble-list", "list.json"];
    if let Some(selector) = slice {
        args.extend_from_slice(&["--slice", selector]);
    }
    args.extend_from_slice(&[
        "--export-3mf",
        "out.3mf",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ]);
    let native = run_native(runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(
        native.code,
        Some(0),
        "{label}: native failed: {}",
        native.stderr
    );
    assert_eq!(
        ares.code,
        Some(0),
        "{label}: ares failed (rc={:?}): {}",
        ares.code,
        ares.stderr
    );
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    let native_keys: Vec<_> = native.files.keys().cloned().collect();
    let ares_keys: Vec<_> = ares.files.keys().cloned().collect();
    assert_eq!(ares_keys, native_keys, "{label}: output inventory");
    assert_eq!(
        result_comparison_bytes(&ares.files["result.json"]),
        result_comparison_bytes(&native.files["result.json"]),
        "{label}: result.json"
    );
    for (name, expected) in &native.files {
        if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(expected, &ares.files[name])
                .unwrap_or_else(|err| panic!("{label} {name}: {err}"));
        }
    }
    let native_3mf = n.join("out/out.3mf");
    let ares_3mf = a.join("out/out.3mf");
    if slice.is_some() {
        compare_sliced_archives(&native_3mf, &ares_3mf);
    } else {
        compare_archive_members(
            &archive_members(&native_3mf),
            &archive_members(&ares_3mf),
            &ares_3mf,
        );
    }
}

fn fixture_path(rel: &str) -> String {
    parity_fixture(rel).display().to_string()
}

#[test]
fn assemble_list_export_3mf_single_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube = fixture_path("cube10.stl");
    let list = json!({
        "plates": [{
            "plate_name": "Plate 1",
            "need_arrange": true,
            "objects": [{
                "path": cube,
                "count": 1,
                "filaments": [1],
                "pos_x": [60],
                "pos_y": [70]
            }]
        }]
    })
    .to_string();
    compare_case(&runner, "list1p-unsliced", &list, None);
    compare_case(&runner, "list1p-slice1", &list, Some("1"));
}

#[test]
fn assemble_list_export_3mf_two_plates_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = tempfile::Builder::new()
        .prefix("assemble-list-3mf-two-mesh-")
        .tempdir()
        .unwrap();
    let prism_path = dir.path().join("prism14.stl");
    fs::write(&prism_path, square_stl([-7.0, -7.0], 14.0, 8.0)).unwrap();
    let cube = fixture_path("cube10.stl");
    let prism = prism_path.display().to_string();
    let list = json!({
        "plates": [
            {
                "plate_name": "Plate 1",
                "need_arrange": true,
                "objects": [{
                    "path": cube,
                    "count": 1,
                    "filaments": [1],
                    "pos_x": [60],
                    "pos_y": [70]
                }]
            },
            {
                "plate_name": "Plate 2",
                "need_arrange": false,
                "objects": [{
                    "path": prism,
                    "count": 1,
                    "filaments": [1],
                    "pos_x": [120],
                    "pos_y": [100]
                }]
            }
        ]
    })
    .to_string();
    compare_case(&runner, "list2p-unsliced", &list, None);
    compare_case(&runner, "list2p-slice0", &list, Some("0"));
    compare_case(&runner, "list2p-slice1", &list, Some("1"));
    compare_case(&runner, "list2p-slice2", &list, Some("2"));
}

#[test]
fn assemble_list_export_3mf_clone_metadata_ranges_and_print_params_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube = fixture_path("cube10.stl");
    let list = json!({
        "plates": [{
            "plate_name": "Plate 1",
            "need_arrange": false,
            "plate_params": {"brim_type": "auto_brim"},
            "objects": [{
                "path": cube,
                "count": 2,
                "filaments": [1, 2],
                "pos_x": [60, 80],
                "pos_y": [60, 60],
                "pos_z": [0, 0],
                "print_params": {"wall_loops": "1"},
                "height_ranges": [{
                    "min_z": 0.0,
                    "max_z": 5.0,
                    "range_params": {"sparse_infill_density": "0%"}
                }]
            }]
        }]
    })
    .to_string();
    compare_case(&runner, "list-clone-ranges-params", &list, None);
}

#[test]
fn assemble_list_export_3mf_arranged_multi_plate_tower_fixed_bin_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube = fixture_path("cube10.stl");
    let list = json!({
        "plates": [
            {
                "plate_name": "Plate 1",
                "need_arrange": false,
                "objects": [{
                    "path": cube,
                    "count": 1,
                    "filaments": [1],
                    "pos_x": [60],
                    "pos_y": [60]
                }]
            },
            {
                "plate_name": "Plate 2",
                "need_arrange": false,
                "objects": [{
                    "path": cube,
                    "count": 1,
                    "filaments": [1],
                    "pos_x": [60],
                    "pos_y": [60]
                }]
            },
            {
                "plate_name": "Plate 3",
                "need_arrange": true,
                "objects": [
                    {"path": cube, "count": 2, "filaments": [1]},
                    {"path": cube, "count": 1, "filaments": [2]}
                ]
            }
        ]
    })
    .to_string();
    compare_case(&runner, "list-arranged-tower-bin", &list, None);
}

#[test]
fn assemble_list_conflicting_slice_reports_native_path_conflict() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_tmp, n, a) = pair_dirs("path-conflict");
    let (settings, filament) = preset_paths();
    let cube = fixture_path("cube10.stl");
    let list = json!({
        "plates": [{
            "plate_name": "Plate 1",
            "need_arrange": false,
            "objects": [
                {"path": cube, "count": 1, "filaments": [1], "pos_x": [60], "pos_y": [70]},
                {"path": cube, "count": 1, "filaments": [1], "pos_x": [60], "pos_y": [70]}
            ]
        }]
    })
    .to_string();
    for root in [&n, &a] {
        fs::write(root.join("list.json"), &list).unwrap();
    }
    let args = [
        "--debug",
        "0",
        "--load-assemble-list",
        "list.json",
        "--slice",
        "1",
        "--export-3mf",
        "out.3mf",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(155), "native: {}", native.stderr);
    assert_eq!(ares.code, native.code, "ares: {}", ares.stderr);
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(
        result_comparison_bytes(&ares.files["result.json"]),
        result_comparison_bytes(&native.files["result.json"])
    );
    assert_eq!(
        ares.files.keys().collect::<Vec<_>>(),
        native.files.keys().collect::<Vec<_>>()
    );
}
