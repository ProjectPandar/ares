//! Parity coverage for 3MF XML config enum/bool substitution across
//! `Metadata/model_settings.config` (object, part, dormant `precise_seam_config:`)
//! and `Metadata/layer_config_ranges.xml` (`bbs_3mf.cpp:2280,3099,5459,5473`,
//! `Config.cpp:668-709`, `Model.cpp:515`, `OrcaSlicer.cpp:521-533,1992`).

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::super::export_3mf::{archive_members, compare_archive_members};
use crate::{
    OrcaRunner, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::repo_root,
};

const BASE_3MF: &str = "tests/parity/export-stl-saved-project/saved.3mf";

#[derive(Default)]
struct Patch<'a> {
    object: &'a [(&'a str, &'a str)],
    part: &'a [(&'a str, &'a str)],
    range: Option<&'a [(&'a str, &'a str)]>,
    project: &'a [(&'a str, &'a str)],
}

#[derive(Clone, Copy)]
enum Route {
    SliceAll,
    Export3mf,
    ExportSettings,
}

fn build_fixture(patch: &Patch<'_>) -> Vec<u8> {
    let source = fs::read(repo_root().join(BASE_3MF)).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut zout = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zin.len() {
        let mut entry = zin.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/model_settings.config" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            if !patch.object.is_empty() {
                let inserted: String = patch
                    .object
                    .iter()
                    .map(|(k, v)| format!("\n    <metadata key=\"{k}\" value=\"{v}\"/>"))
                    .collect();
                let anchor = r#"<metadata key="name" value="cube10.stl"/>"#;
                assert!(xml.contains(anchor));
                xml = xml.replacen(anchor, &format!("{anchor}{inserted}"), 1);
            }
            if !patch.part.is_empty() {
                let inserted: String = patch
                    .part
                    .iter()
                    .map(|(k, v)| format!("\n      <metadata key=\"{k}\" value=\"{v}\"/>"))
                    .collect();
                let anchor = r#"<part id="1" subtype="normal_part">"#;
                assert!(xml.contains(anchor));
                xml = xml.replacen(anchor, &format!("{anchor}{inserted}"), 1);
            }
            zout.start_file(name, SimpleFileOptions::default()).unwrap();
            zout.write_all(xml.as_bytes()).unwrap();
        } else if name == "Metadata/project_settings.config" && !patch.project.is_empty() {
            let mut cfg: Value = serde_json::from_reader(&mut entry).unwrap();
            for &(key, value) in patch.project {
                cfg[key] = json!(value);
            }
            zout.start_file(name, SimpleFileOptions::default()).unwrap();
            serde_json::to_writer(&mut zout, &cfg).unwrap();
        } else {
            zout.raw_copy_file(entry).unwrap();
        }
    }
    if let Some(options) = patch.range {
        let body: String = options
            .iter()
            .map(|(k, v)| format!("\n   <option opt_key=\"{k}\">{v}</option>"))
            .collect();
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n <object id=\"1\">\n  <range min_z=\"0\" max_z=\"5\">{body}\n  </range>\n </object>\n</objects>"
        );
        zout.start_file(
            "Metadata/layer_config_ranges.xml",
            SimpleFileOptions::default(),
        )
        .unwrap();
        zout.write_all(xml.as_bytes()).unwrap();
    }
    zout.finish().unwrap().into_inner()
}

fn run_side(base: &Path, side: &str, bin: &Path, args: &[&str], bytes: &[u8]) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = base.join(format!("{side}-app"));
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("in.3mf"), bytes).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .arg("--debug")
            .arg("0")
            .args(args)
            .arg("in.3mf"),
    );
    (output, cwd)
}

fn warning_lines(output: &Output, cwd: &Path) -> Vec<String> {
    let prefix = format!("warning: {}/in.3mf: ", cwd.display());
    std::str::from_utf8(&output.stderr)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("warning: "))
        .map(|line| line.replacen(&prefix, "warning: <in.3mf>: ", 1))
        .collect()
}

fn normalized_result_json(cwd: &Path) -> Vec<u8> {
    let raw = result_comparison_bytes(&fs::read(cwd.join("out/result.json")).unwrap());
    let text = String::from_utf8(raw).unwrap();
    text.replace(&format!("{}/in.3mf", cwd.display()), "<in.3mf>")
        .into_bytes()
}

fn compare_route(root: &Path, runner: &OrcaRunner, case: &str, route: Route, fixture: &[u8]) {
    let args: &[&str] = match route {
        Route::SliceAll => &["--slice", "0", "--outputdir", "out"],
        Route::Export3mf => &["--export-3mf", "exp.3mf", "--outputdir", "out"],
        Route::ExportSettings => &[
            "--export-settings",
            "out/settings.json",
            "--outputdir",
            "out",
        ],
    };
    let base = root.join(case);
    let (native, native_dir) = run_side(&base, "native", runner.bin(), args, fixture);
    assert!(
        native.status.success(),
        "Native {case}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        args,
        fixture,
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        warning_lines(&ares, &ares_dir),
        warning_lines(&native, &native_dir),
        "{case}: substitution stderr lines"
    );
    assert_eq!(
        normalized_result_json(&ares_dir),
        normalized_result_json(&native_dir),
        "{case}: result.json"
    );
    match route {
        Route::SliceAll => {
            compare_ordered_bytes_generator_only(
                &fs::read(native_dir.join("out/plate_1.gcode")).unwrap(),
                &fs::read(ares_dir.join("out/plate_1.gcode")).unwrap(),
            )
            .unwrap();
        }
        Route::Export3mf => {
            compare_archive_members(
                &archive_members(&native_dir.join("out/exp.3mf")),
                &archive_members(&ares_dir.join("out/exp.3mf")),
                &ares_dir.join("out/exp.3mf"),
            );
        }
        Route::ExportSettings => {
            assert_eq!(
                fs::read(ares_dir.join("out/settings.json")).unwrap(),
                fs::read(native_dir.join("out/settings.json")).unwrap(),
                "{case}: settings.json"
            );
        }
    }
}

#[test]
fn object_invalid_enum_and_bool_substitutions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("model-settings-object-subst");
    let infill = build_fixture(&Patch {
        object: &[("sparse_infill_pattern", "bogus")],
        ..Default::default()
    });
    for (suffix, route) in [
        ("infill-slice0", Route::SliceAll),
        ("infill-exp3mf", Route::Export3mf),
        ("infill-expset", Route::ExportSettings),
    ] {
        compare_route(&root, &runner, suffix, route, &infill);
    }
    for (case, key, value) in [
        ("seam-enum", "seam_position", "bogus"),
        ("brim-enum", "brim_type", "bogus"),
        ("regonly-enum", "timelapse_type", "bogus"),
        ("enums-vec", "extruder_type", "bogus"),
        ("bool-bogus", "enable_support", "bogus"),
        ("bool-on", "enable_support", "on"),
        ("bools-vec", "filament_is_support", "bogus"),
    ] {
        let fixture = build_fixture(&Patch {
            object: &[(key, value)],
            ..Default::default()
        });
        compare_route(&root, &runner, case, Route::Export3mf, &fixture);
    }
}

#[test]
fn part_and_dormant_seam_substitutions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("model-settings-part-subst");
    let part_infill = build_fixture(&Patch {
        part: &[("sparse_infill_pattern", "bogus")],
        ..Default::default()
    });
    compare_route(&root, &runner, "part-slice0", Route::SliceAll, &part_infill);
    compare_route(
        &root,
        &runner,
        "part-exp3mf",
        Route::Export3mf,
        &part_infill,
    );
    let part_bool = build_fixture(&Patch {
        part: &[("only_one_wall_top", "bogus")],
        ..Default::default()
    });
    compare_route(&root, &runner, "part-bool", Route::Export3mf, &part_bool);
    let dormant_active = build_fixture(&Patch {
        part: &[
            ("volume_type", "modifier_part"),
            ("precise_seam_type", "precise_seam_center"),
            ("precise_seam_config:sparse_infill_pattern", "bogus"),
        ],
        ..Default::default()
    });
    compare_route(
        &root,
        &runner,
        "dormant-seam-active",
        Route::Export3mf,
        &dormant_active,
    );
    let dormant_inert = build_fixture(&Patch {
        part: &[("precise_seam_config:sparse_infill_pattern", "bogus")],
        ..Default::default()
    });
    compare_route(
        &root,
        &runner,
        "dormant-seam-inert",
        Route::Export3mf,
        &dormant_inert,
    );
}

#[test]
fn layer_config_ranges_and_cross_source_dedup_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("model-settings-range-dedup");
    for (case, key, value) in [
        ("range-enum", "sparse_infill_pattern", "bogus"),
        ("range-bool", "only_one_wall_top", "bogus"),
    ] {
        let fixture = build_fixture(&Patch {
            range: Some(&[(key, value)]),
            ..Default::default()
        });
        compare_route(&root, &runner, case, Route::Export3mf, &fixture);
    }
    let combined = build_fixture(&Patch {
        project: &[("seam_position", "bogus_proj")],
        object: &[("wall_generator", "bogus_obj")],
        part: &[("sparse_infill_pattern", "bogus_dup")],
        range: Some(&[("sparse_infill_pattern", "bogus_dup")]),
    });
    compare_route(
        &root,
        &runner,
        "cross-source-dedup",
        Route::Export3mf,
        &combined,
    );
    let api: Vec<_> = ares_core::project_config_substitutions(&combined)
        .unwrap()
        .into_iter()
        .map(|s| (s.key, s.old_value, s.new_value))
        .collect();
    let expected: Vec<_> = [
        ("seam_position", "bogus_proj", "aligned"),
        ("sparse_infill_pattern", "bogus_dup", "crosshatch"),
        ("wall_generator", "bogus_obj", "arachne"),
    ]
    .into_iter()
    .map(|(k, o, n)| (k.to_owned(), o.to_owned(), n.to_owned()))
    .collect();
    assert_eq!(api, expected);
}

#[test]
fn model_settings_guards_and_refusals_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("model-settings-guards");
    for (case, route, key, value) in [
        (
            "valid-type-non-wl",
            Route::SliceAll,
            "sparse_infill_pattern",
            "monotonic",
        ),
        (
            "unknown-key",
            Route::Export3mf,
            "totally_unknown_opt_xyz",
            "foo",
        ),
        ("legacy-ignored", Route::Export3mf, "fill_pattern", "bogus"),
    ] {
        let fixture = build_fixture(&Patch {
            object: &[(key, value)],
            ..Default::default()
        });
        compare_route(&root, &runner, case, route, &fixture);
    }

    for (case, key, value) in [
        ("int-abc", "wall_loops", "abc"),
        ("float-empty", "layer_height", ""),
        ("bools-non-enum", "filament_is_support", "123"),
    ] {
        let fixture = build_fixture(&Patch {
            object: &[(key, value)],
            ..Default::default()
        });
        let base = root.join(case);
        let args = &["--export-3mf", "exp.3mf", "--outputdir", "out"];
        let (native, native_dir) = run_side(&base, "native", runner.bin(), args, &fixture);
        let (ares, ares_dir) = run_side(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            args,
            &fixture,
        );
        assert!(!native.status.success(), "Native {case} should fail");
        assert!(!ares.status.success(), "Ares {case} should fail");
        assert!(!native_dir.join("out/exp.3mf").exists());
        assert!(!ares_dir.join("out/exp.3mf").exists());
    }
}
