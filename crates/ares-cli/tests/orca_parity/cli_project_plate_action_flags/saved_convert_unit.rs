use std::{ffi::OsString, fs, path::Path};

use super::{
    OrcaRunner, compare_ordered_bytes_generator_only, saved_force_arrange::stage,
    saved_scale::assert_native_geometry,
};
use crate::{
    artifacts,
    case_support::{cli_no_check::run, export_3mf_sliced_rejection::rewrite_project},
    native_environment,
    native_wall_clock::result_comparison_bytes,
};

const OBJECT_MODEL: &str = "3D/Objects/notched-90.stl_1.model";

#[test]
fn saved_plate_convert_unit_leaves_millimeter_geometry_unchanged() {
    compare_units("millimeter", None, [28.0, 12.0], 10);
}

#[test]
fn saved_plate_convert_unit_restores_meter_geometry() {
    compare_units("meters", Some(0.001), [28.0, 12.0], 10);
}

#[test]
fn saved_plate_convert_unit_restores_inch_geometry() {
    compare_units("inches", Some(1.0 / 25.4), [28.0, 12.0], 10);
}

#[test]
fn saved_plate_convert_unit_follows_argv_order_with_ground() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate convert-unit Native unavailable");
        return;
    };
    let root = tempdir("saved-plate-convert-unit-ground-");
    stage_scaled(runner.bin(), &root, Some(0.001));
    let saved = root.join("saved.3mf");
    let ground_first = slice_case(
        runner.bin(),
        &root.join("ground-first"),
        SliceCase {
            tag: "ground-first",
            saved: &saved,
            flags: &["--ground-face-normal", "1,0,0", "--convert-unit"],
            extent: Some([28.0, 12.0]),
            layers: 10,
        },
    );
    let convert_first = slice_case(
        runner.bin(),
        &root.join("convert-first"),
        SliceCase {
            tag: "convert-first",
            saved: &saved,
            flags: &["--convert-unit", "--ground-face-normal", "1,0,0"],
            extent: Some([2.0, 12.0]),
            layers: 140,
        },
    );
    if compare_ordered_bytes_generator_only(&ground_first, &convert_first).is_ok() {
        panic!("Native convert-unit order did not change grounded geometry");
    }
}

#[test]
fn saved_plate_convert_unit_follows_argv_order_with_scale() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate convert-unit Native unavailable");
        return;
    };
    let root = tempdir("saved-plate-convert-unit-scale-");
    stage_scaled(runner.bin(), &root, None);
    let saved = root.join("saved.3mf");
    let scaled = slice_case(
        runner.bin(),
        &root.join("scale-convert"),
        SliceCase {
            tag: "scale-convert",
            saved: &saved,
            flags: &["--scale", "0.1", "--convert-unit"],
            extent: None,
            layers: 17,
        },
    );
    let control = slice_case(
        runner.bin(),
        &root.join("control"),
        SliceCase {
            tag: "control",
            saved: &saved,
            flags: &[],
            extent: Some([28.0, 12.0]),
            layers: 10,
        },
    );
    if compare_ordered_bytes_generator_only(&control, &scaled).is_ok() {
        panic!("Native scale-before-convert did not change the control G-code");
    }
}

fn compare_units(tag: &str, factor: Option<f64>, extent: [f64; 2], layers: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate convert-unit Native unavailable");
        return;
    };
    let root = tempdir(&format!("saved-plate-convert-unit-{tag}-"));
    stage_scaled(runner.bin(), &root, factor);
    let saved = root.join("saved.3mf");
    slice_case(
        runner.bin(),
        &root,
        SliceCase {
            tag,
            saved: &saved,
            flags: &["--convert-unit"],
            extent: Some(extent),
            layers,
        },
    );
}

struct SliceCase<'a> {
    tag: &'a str,
    saved: &'a Path,
    flags: &'a [&'a str],
    extent: Option<[f64; 2]>,
    layers: usize,
}

fn slice_case(native_bin: &Path, case_root: &Path, case: SliceCase<'_>) -> Vec<u8> {
    let SliceCase {
        tag,
        saved,
        flags,
        extent,
        layers,
    } = case;
    let argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(flags.iter().copied())
        .map(OsString::from)
        .chain([saved.as_os_str().to_owned()])
        .collect();
    let native = run(native_bin, case_root, "native", &argv);
    let native_cwd = case_root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native {tag} at {case_root:?}: {}",
        String::from_utf8_lossy(&native.stderr),
    );
    assert_eq!(inventory(&native_cwd), ["plate_1.gcode", "result.json"]);
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    if let Some(extent) = extent {
        assert_native_geometry(&native_gcode, extent, layers, &native_cwd);
    } else {
        let text = std::str::from_utf8(&native_gcode).unwrap();
        assert!(
            text.lines()
                .any(|line| line == format!("; total layer number: {layers}")),
            "Native {tag}: expected {layers} layers at {native_cwd:?}"
        );
        assert!(
            text.lines().any(
                |line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched-90.stl_")
                    && line.contains(" CENTER=66,66 ")
            ),
            "Native {tag}: missing prism at (66,66)"
        );
    }
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], 0, "Native {tag}");
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        case_root,
        "ares",
        &argv,
    );
    let ares_cwd = case_root.join("ares/cwd");
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares {tag} at {case_root:?}: {}",
        String::from_utf8_lossy(&ares.stderr),
    );
    assert_eq!(inventory(&ares_cwd), ["plate_1.gcode", "result.json"]);
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "Ares {tag} report differs at {case_root:?}"
    );
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|difference| panic!("Ares {tag} G-code differs: {difference}"));
    native_gcode
}

fn tempdir(prefix: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn stage_scaled(native: &Path, root: &Path, factor: Option<f64>) {
    stage(native, root);
    let Some(factor) = factor else {
        return;
    };
    let archive = fs::read(root.join("saved.3mf")).unwrap();
    let rewritten = rewrite_project(&archive, |name, xml| {
        if name == OBJECT_MODEL {
            scale_vertices(xml, factor)
        } else {
            xml.to_owned()
        }
    });
    fs::write(root.join("saved.3mf"), rewritten).unwrap();
}

fn scale_vertices(xml: &str, factor: f64) -> String {
    xml.split_inclusive('\n')
        .map(|line| {
            if !line.contains("<vertex ") {
                return line.to_owned();
            }
            let mut out = line.to_owned();
            for axis in ["x", "y", "z"] {
                let key = format!(" {axis}=\"");
                let Some(start) = out.find(&key) else {
                    continue;
                };
                let value_start = start + key.len();
                let value_end = value_start + out[value_start..].find('"').unwrap();
                let value: f64 = out[value_start..value_end].parse().unwrap();
                let scaled = format_12_significant(value * factor);
                out.replace_range(value_start..value_end, &scaled);
            }
            out
        })
        .collect()
}

fn format_12_significant(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let magnitude = value.abs().log10().floor() as i32;
    let decimals = (11 - magnitude).max(0) as usize;
    format!("{value:.decimals$}")
}

fn inventory(cwd: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(cwd.join("out"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
