use std::{fs, path::Path};

use super::route_harness::{
    assert_equal_outputs, normalize_gcode, normalize_result_json, parity_fixture, preset_paths,
    run_ares, run_native,
};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};

fn binary_stl_with_scale(scale: f32) -> Vec<u8> {
    let source = fs::read(parity_fixture("cli-info/cube10-open.stl")).unwrap();
    if scale == 1.0 {
        return source;
    }
    let mut out = source[..84].to_vec();
    let facets = u32::from_le_bytes(source[80..84].try_into().unwrap()) as usize;
    for index in 0..facets {
        let start = 84 + index * 50;
        let facet = &source[start..start + 50];
        out.extend_from_slice(&facet[..12]);
        for bytes in facet[12..48].as_chunks::<4>().0 {
            let value = (f64::from(f32::from_le_bytes(*bytes)) * f64::from(scale)) as f32;
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&facet[48..]);
    }
    out
}

fn write_fixture(root: &Path, name: &str, scale: f32) -> String {
    let path = root.join(name);
    fs::write(&path, binary_stl_with_scale(scale)).unwrap();
    path.display().to_string()
}

fn pair_dirs(root: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let native = root.join("native");
    let ares = root.join("ares");
    fs::create_dir_all(&native).unwrap();
    fs::create_dir_all(&ares).unwrap();
    (native, ares)
}

#[test]
fn repair_position_relative_to_convert_unit_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("repair-convert-order-")
        .tempdir()
        .unwrap();
    let metre = write_fixture(tmp.path(), "hole_m.stl", 0.002);
    for (label, args) in [
        (
            "repair-before-convert",
            vec!["--repair", "--convert-unit", "--info", metre.as_str()],
        ),
        (
            "convert-before-repair",
            vec!["--convert-unit", "--repair", "--info", metre.as_str()],
        ),
    ] {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = pair_dirs(&root);
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_equal_outputs(label, &native, &ares);
    }
}

#[test]
fn repair_position_relative_to_assemble_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("repair-assemble-order-")
        .tempdir()
        .unwrap();
    let hole = write_fixture(tmp.path(), "hole.stl", 1.0);
    let root = tmp.path().join("repair-before-assemble");
    let (native_dir, ares_dir) = pair_dirs(&root);
    let args = [
        "--repair",
        "--assemble",
        "--export-3mf",
        "out.3mf",
        hole.as_str(),
    ];
    let native = run_native(&runner, &native_dir, &args);
    let ares = run_ares(&ares_dir, None, &args);
    assert_eq!(ares.code, native.code);
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    let native_3mf = native_dir.join("out/out.3mf");
    let ares_3mf = ares_dir.join("out/out.3mf");
    compare_archive_members(
        &archive_members(&native_3mf),
        &archive_members(&ares_3mf),
        &ares_3mf,
    );
}

#[test]
fn repair_step_routes_keep_original_results() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("repair-step-")
        .tempdir()
        .unwrap();
    let step = tmp.path().join("cube.step");
    fs::copy(parity_fixture("export-stl-direct/cube.step"), &step).unwrap();
    let step = step.display().to_string();
    for (label, flags) in [
        ("info", &["--info"][..]),
        ("stl", &["--export-stl"][..]),
        ("3mf", &["--export-3mf", "out.3mf"][..]),
    ] {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = pair_dirs(&root);
        let args: Vec<&str> = ["--repair"]
            .into_iter()
            .chain(flags.iter().copied())
            .chain([step.as_str()])
            .collect();
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_equal_outputs(label, &native, &ares);
    }
    let (settings, filament) = preset_paths();
    for (label, rotate) in [("plain", None), ("rotate", Some("30"))] {
        let root = tmp.path().join(label);
        let (plain_dir, repair_dir) = pair_dirs(&root);
        let run = |dir: &Path, repair: bool| {
            let mut args = vec!["--slice", "0"];
            if let Some(degrees) = rotate {
                args.extend(["--rotate", degrees]);
            }
            args.extend([
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
            ]);
            if repair {
                args.push("--repair");
            }
            args.push(step.as_str());
            run_ares(dir, None, &args)
        };
        let plain = run(&plain_dir, false);
        let repair = run(&repair_dir, true);
        assert_eq!(repair.code, Some(0), "{label}: {}", repair.stderr);
        assert_eq!(plain.code, repair.code, "{label}: exit");
        assert_eq!(plain.stdout, repair.stdout, "{label}: stdout");
        assert_eq!(plain.stderr, repair.stderr, "{label}: stderr");
        assert_eq!(
            plain.files.keys().collect::<Vec<_>>(),
            repair.files.keys().collect::<Vec<_>>()
        );
        for (name, expected) in &plain.files {
            let actual = &repair.files[name];
            if name == "result.json" {
                assert_eq!(
                    normalize_result_json(actual),
                    normalize_result_json(expected),
                    "{label}: result.json"
                );
            } else if name.ends_with(".gcode") {
                assert_eq!(
                    normalize_gcode(actual),
                    normalize_gcode(expected),
                    "{label}: gcode"
                );
            } else {
                assert_eq!(actual, expected, "{label}: {name}");
            }
        }
    }
}
