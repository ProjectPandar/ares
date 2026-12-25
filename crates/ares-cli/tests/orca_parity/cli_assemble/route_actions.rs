use std::{fs, path::Path};

use serde_json::json;

use super::route_harness::{
    assert_equal_outputs, parity_fixture, preset_paths, run_ares, run_native,
};
use crate::runner::OrcaRunner;

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-route-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, rel: &str, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn assemble_slice_subcommand_non_bbl_3mf_with_model_settings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let fixture = fs::read(parity_fixture(
        "two-loaded-filament-arrange/plain-extruder2.3mf",
    ))
    .unwrap();
    let (_tmp, n, a) = pair_dirs("d1-plain-extruder2");
    write_pair(&n, &a, "in/plain-extruder2.3mf", &fixture);
    let args = [
        "--assemble",
        "--slice",
        "1",
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "in/plain-extruder2.3mf",
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, Some("slice"), &args);
    assert_eq!(native.code, Some(0));
    assert_equal_outputs("d1-plain-extruder2-subcmd", &native, &ares, false);
}

#[test]
fn assemble_slice_subcommand_single_stl_slice_2_writes_no_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let (_tmp, n, a) = pair_dirs("d2-subcmd-s2");
    write_pair(&n, &a, "in/a.stl", &cube);
    let args = [
        "--assemble",
        "--slice",
        "2",
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "in/a.stl",
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, Some("slice"), &args);
    assert_eq!(native.code, Some(0));
    assert!(!native.files.contains_key("plate_1.gcode"));
    assert_equal_outputs("d2-subcmd-s2", &native, &ares, false);
}

#[test]
fn load_assemble_list_multi_plate_slice_selection() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let cube_small = fs::read(parity_fixture("cube08.stl")).unwrap();

    let list_1p = serde_json::to_vec(&json!({
        "plates": [{
            "plate_name": "p1",
            "need_arrange": true,
            "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1]}]
        }]
    }))
    .unwrap();
    {
        let (_tmp, n, a) = pair_dirs("d2-list-1p-s2");
        write_pair(&n, &a, "in/a.stl", &cube);
        write_pair(&n, &a, "in/list.json", &list_1p);
        let args = [
            "--load-assemble-list",
            "in/list.json",
            "--slice",
            "2",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0));
        assert!(!native.files.contains_key("plate_1.gcode"));
        assert_equal_outputs("d2-list-1p-s2", &native, &ares, false);
    }

    let list_2p = serde_json::to_vec(&json!({
        "plates": [
            {
                "plate_name": "p1",
                "need_arrange": true,
                "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1]}]
            },
            {
                "plate_name": "p2",
                "need_arrange": true,
                "objects": [{"path": "in/b.stl", "count": 1, "filaments": [1]}]
            }
        ]
    }))
    .unwrap();
    for slice_arg in ["0", "1", "2"] {
        let (_tmp, n, a) = pair_dirs(&format!("d2-list-2p-s{slice_arg}"));
        write_pair(&n, &a, "in/a.stl", &cube);
        write_pair(&n, &a, "in/b.stl", &cube_small);
        write_pair(&n, &a, "in/list.json", &list_2p);
        let args = [
            "--load-assemble-list",
            "in/list.json",
            "--slice",
            slice_arg,
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0));
        // Object ID parity (`; model label id:`) is tracked as open for the object-ID slice.
        assert_equal_outputs(&format!("d2-list-2p-s{slice_arg}"), &native, &ares, true);
    }
}

#[test]
fn load_assemble_list_info_and_export_stl() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = preset_paths();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let cube_small = fs::read(parity_fixture("cube08.stl")).unwrap();

    let list_1p_arranged = serde_json::to_vec(&json!({
        "plates": [{
            "plate_name": "p1",
            "need_arrange": true,
            "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1]}]
        }]
    }))
    .unwrap();
    let list_1p_fixed = serde_json::to_vec(&json!({
        "plates": [{
            "plate_name": "p1",
            "need_arrange": false,
            "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1], "pos_x": [100.0], "pos_y": [100.0], "pos_z": [0.0]}]
        }]
    }))
    .unwrap();
    let list_2p = serde_json::to_vec(&json!({
        "plates": [
            {
                "plate_name": "p1",
                "need_arrange": true,
                "objects": [{"path": "in/a.stl", "count": 1, "filaments": [1]}]
            },
            {
                "plate_name": "p2",
                "need_arrange": true,
                "objects": [{"path": "in/b.stl", "count": 1, "filaments": [1]}]
            }
        ]
    }))
    .unwrap();

    for (tag, list_bytes) in [
        ("1p-arranged", &list_1p_arranged),
        ("1p-fixed", &list_1p_fixed),
        ("2p", &list_2p),
    ] {
        for (act_tag, action_args) in [
            ("info", &["--info"][..]),
            ("export-stl", &["--export-stl"][..]),
            ("export-stls", &["--export-stls", "out/custom-stls"][..]),
        ] {
            let label = format!("d2-list-{tag}-{act_tag}");
            let (_tmp, n, a) = pair_dirs(&label);
            write_pair(&n, &a, "in/a.stl", &cube);
            write_pair(&n, &a, "in/b.stl", &cube_small);
            write_pair(&n, &a, "in/list.json", list_bytes);
            let mut args = vec![
                "--load-assemble-list",
                "in/list.json",
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
            ];
            args.extend_from_slice(action_args);
            let native = run_native(&runner, &n, &args);
            let ares = run_ares(&a, None, &args);
            assert_eq!(native.code, Some(0), "{label}");
            assert_equal_outputs(&label, &native, &ares, false);
        }
    }
}

#[test]
fn load_assemble_list_rejects_every_cli_transform() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let expected_log = "load_assemble_list should not be used with input model files to load and should not be sued with transforms";
    let list_bytes = b"{\"plates\":[]}";
    let cases: &[(&str, &[&str])] = &[
        ("arrange", &["--arrange", "0"]),
        ("repetitions", &["--repetitions", "1"]),
        ("ensure-on-bed", &["--ensure-on-bed=0"]),
        ("assemble", &["--assemble"]),
        ("convert-unit", &["--convert-unit"]),
        ("orient", &["--orient", "0"]),
        ("repair", &["--repair=0"]),
        ("rotate", &["--rotate", "0"]),
        ("rotate-x", &["--rotate-x", "0"]),
        ("rotate-y", &["--rotate-y", "0"]),
        ("ground-largest-face", &["--ground-largest-face=0"]),
        ("ground-face-normal", &["--ground-face-normal", "0,0,1"]),
        ("ground-face-point", &["--ground-face-point", "0,0,0"]),
        ("scale", &["--scale", "1"]),
    ];
    for &(name, flags) in cases {
        let label = format!("d7-conflict-{name}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/list.json", list_bytes);
        let mut args = vec!["--load-assemble-list", "in/list.json", "--slice", "0"];
        args.extend_from_slice(flags);
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(254), "{label}");
        assert_equal_outputs(&label, &native, &ares, false);
        assert!(
            native.log_lines.iter().any(|l| l == expected_log),
            "{label}: native log {:?}",
            native.log_lines
        );
        assert!(
            ares.log_lines.iter().any(|l| l == expected_log),
            "{label}: ares log {:?}",
            ares.log_lines
        );
    }
}
