//! One plate's gate between `Print::process` and the archive
//! (`OrcaSlicer.cpp:7128-7286`): conflicts, warnings, G-code outside the
//! printable area and template errors, on every `--export-3mf` input route.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::OrcaRunner;
use super::plain_multi_support::{export, zip_members, zip_write};
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

#[path = "plate_failures/late_templates.rs"]
mod late_templates;
#[path = "plate_failures/plates.rs"]
mod plates;

const MISSING: &str = "{ares_missing_variable}";

type Inputs<'a> = &'a [(&'a str, &'a [u8])];

fn fixture(path: &str) -> Vec<u8> {
    fs::read(repo_root().join("tests/parity").join(path)).unwrap()
}

/// The saved project with the given project settings replaced.
fn with_settings(project: &[u8], changes: &Value) -> Vec<u8> {
    let mut members = zip_members(project);
    let (_, bytes) = members
        .iter_mut()
        .find(|(name, _)| name == "Metadata/project_settings.config")
        .unwrap();
    let mut settings: Value = serde_json::from_slice(bytes).unwrap();
    merge(&mut settings, changes);
    *bytes = serde_json::to_vec(&settings).unwrap();
    zip_write(&members)
}

fn merge(settings: &mut Value, changes: &Value) {
    for (key, value) in changes.as_object().unwrap() {
        settings[key] = value.clone();
    }
}

fn cuboid(min: [f64; 3], size: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
    let corner = |index: usize| {
        std::array::from_fn(|axis| {
            min[axis] + size[axis] * f64::from((index >> (2 - axis)) as u8 & 1)
        })
    };
    [
        [0, 1, 3],
        [0, 3, 2],
        [4, 6, 7],
        [4, 7, 5],
        [0, 4, 5],
        [0, 5, 1],
        [2, 3, 7],
        [2, 7, 6],
        [0, 2, 6],
        [0, 6, 4],
        [1, 5, 7],
        [1, 7, 3],
    ]
    .into_iter()
    .map(|face| face.map(corner))
    .collect()
}

fn stl(solids: &[Vec<[[f64; 3]; 3]>]) -> Vec<u8> {
    let mut text = "solid a\n".to_owned();
    for face in solids.iter().flatten() {
        text += "facet normal 0 0 0\nouter loop\n";
        for [x, y, z] in face {
            text += &format!("vertex {x} {y} {z}\n");
        }
        text += "endloop\nendfacet\n";
    }
    (text + "endsolid a\n").into_bytes()
}

fn plain(objects: &[Vec<[[f64; 3]; 3]>]) -> Vec<u8> {
    let (mut resources, mut build) = (String::new(), String::new());
    for (index, faces) in objects.iter().enumerate() {
        let id = index + 1;
        let (mut vertices, mut triangles) = (String::new(), String::new());
        for (face, corners) in faces.iter().enumerate() {
            for [x, y, z] in corners {
                vertices += &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#);
            }
            let [a, b, c] = [3 * face, 3 * face + 1, 3 * face + 2];
            triangles += &format!(r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#);
        }
        resources += &format!(
            r#"<object id="{id}" type="model"><mesh><vertices>{vertices}</vertices><triangles>{triangles}</triangles></mesh></object>"#
        );
        build += &format!(r#"<item objectid="{id}"/>"#);
    }
    let mut members = zip_members(&super::plain_multi_support::plain());
    members
        .iter_mut()
        .find(|(name, _)| name == "3D/3dmodel.model")
        .unwrap()
        .1 = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>{resources}</resources><build>{build}</build></model>"#
    )
    .into_bytes();
    zip_write(&members)
}

fn cube() -> Vec<[[f64; 3]; 3]> {
    cuboid([100.0, 100.0, 0.0], [20.0, 20.0, 10.0])
}

/// Two slabs with nothing between them.
fn gap() -> Vec<[[f64; 3]; 3]> {
    [
        cuboid([100.0, 100.0, 0.0], [20.0, 20.0, 2.0]),
        cuboid([100.0, 100.0, 4.0], [20.0, 20.0, 2.0]),
    ]
    .concat()
}

/// Loaded presets with the given machine and process changes.
fn presets(root: &Path, name: &str, machine: &Value, process: &Value) -> Vec<String> {
    let source = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let directory = root.join("presets").join(name);
    fs::create_dir_all(&directory).unwrap();
    let write = |file: &str, changes: &Value| {
        let mut preset: Value =
            serde_json::from_slice(&fs::read(source.join(file)).unwrap()).unwrap();
        merge(&mut preset, changes);
        let path = directory.join(file);
        fs::write(&path, serde_json::to_vec(&preset).unwrap()).unwrap();
        path.display().to_string()
    };
    vec![
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            write("machine.json", machine),
            write("process.json", process)
        ),
        "--load-filaments".to_owned(),
        source.join("filament.json").display().to_string(),
    ]
}

/// A bed smaller than the skirt.
fn small_bed() -> (Value, Value) {
    (
        json!({"printable_area": ["0x0", "120x0", "120x120", "0x120"]}),
        json!({"skirt_distance": "55", "skirt_loops": "1"}),
    )
}

fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Everything except the generator name and time of the first header lines.
fn gcode(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with("; generated by "))
        .fold(String::new(), |text, line| text + line + "\n")
}

/// Runs both programs with `--outputdir out` and compares the exit code,
/// stderr, the result, the files and every G-code file. Returns Native's files.
fn compare(
    (runner, case): (&OrcaRunner, &str),
    options: &[&str],
    inputs: Inputs<'_>,
    code: i32,
) -> Vec<String> {
    let base = runner.work_dir().join("plate-failures").join(case);
    let args: Vec<&str> = ["--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .chain(inputs.iter().map(|(name, _)| *name))
        .collect();
    let run = |side: &str, program: &Path| {
        fs::create_dir_all(base.join(side).join("out")).unwrap();
        export(&base, side, program, &args, inputs)
    };
    let (native, native_dir) = run("native", runner.bin());
    let (ares, ares_dir) = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    let [native_out, ares_out]: [PathBuf; 2] = [native_dir, ares_dir].map(|dir| dir.join("out"));
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    assert_eq!(
        native.status.code(),
        Some(code),
        "Native {case}: {}",
        text(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        Some(code),
        "Ares {case}: {}",
        text(&ares.stderr)
    );
    assert_eq!(text(&ares.stderr), text(&native.stderr), "stderr of {case}");
    let result = |out: &Path| {
        text(&result_comparison_bytes(
            &fs::read(out.join("result.json")).unwrap(),
        ))
    };
    assert_eq!(
        result(&ares_out),
        result(&native_out),
        "result.json of {case}"
    );
    let expected = files(&native_out);
    assert_eq!(files(&ares_out), expected, "files of {case}");
    for name in expected.iter().filter(|name| name.contains(".gcode")) {
        assert!(
            gcode(&ares_out.join(name)) == gcode(&native_out.join(name)),
            "{name} of {case} differs in {ares_out:?}"
        );
    }
    if expected.iter().any(|name| name == "x.3mf") {
        compare_sliced_archives(&native_out.join("x.3mf"), &ares_out.join("x.3mf"));
    }
    expected
}

fn export_options<'a>(presets: &'a [String], options: &[&'a str]) -> Vec<&'a str> {
    presets
        .iter()
        .map(String::as_str)
        .chain(options.iter().copied())
        .chain(["--export-3mf", "x.3mf"])
        .collect()
}

#[test]
fn saved_export_rejects_path_conflicts_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = fixture("mesh-edge-pairing/crossing-gaps.3mf");
    let broken = with_settings(&project, &json!({"machine_end_gcode": MISSING}));
    for (case, options, input, code) in [
        ("all", &["--slice", "0"][..], &project, 155),
        ("all-broken-template", &["--slice", "0"], &broken, 155),
        (
            "all-min-save",
            &["--slice", "0", "--min-save"],
            &project,
            155,
        ),
        (
            "one-min-save",
            &["--slice", "1", "--min-save"],
            &project,
            155,
        ),
        (
            "one-uptodate",
            &["--uptodate", "--slice", "1"],
            &project,
            155,
        ),
        (
            "all-late-no-check",
            &["--slice", "0", "--no-check"],
            &project,
            155,
        ),
        ("all-no-check", &["--no-check", "--slice", "0"], &project, 0),
    ] {
        let options = export_options(&[], options);
        compare(
            (&runner, &format!("saved-conflict-{case}")),
            &options,
            &[("in.3mf", input)],
            code,
        );
    }
}

#[test]
fn preset_export_rejects_path_conflicts_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = presets(runner.work_dir(), "ok", &json!({}), &json!({}));
    let a = stl(&[cuboid([0.0; 3], [20.0, 20.0, 10.0])]);
    let b = stl(&[cuboid([0.0; 3], [16.0, 16.0, 8.0])]);
    let crossing = plain(&[cube(), cuboid([110.0, 110.0, 0.0], [20.0, 20.0, 8.0])]);
    let saved = fixture("mesh-edge-pairing/crossing-gaps.3mf");
    let stls: Inputs<'_> = &[("a.stl", &a), ("b.stl", &b)];
    for (route, inputs) in [
        ("stl", stls),
        ("plain", &[("in.3mf", crossing.as_slice())]),
        ("saved", &[("in.3mf", saved.as_slice())]),
    ] {
        for selection in ["0", "1"] {
            let options = export_options(&presets, &["--slice", selection, "--arrange", "0"]);
            compare(
                (&runner, &format!("conflict-{route}-{selection}")),
                &options,
                inputs,
                155,
            );
        }
    }
}

#[test]
fn preset_export_rejects_critical_warnings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let presets = presets(runner.work_dir(), "ok", &json!({}), &json!({}));
    let mesh = stl(&[gap()]);
    let project = plain(&[gap()]);
    for (route, input) in [("in.stl", &mesh), ("in.3mf", &project)] {
        for (case, options, code) in [
            ("all", &["--slice", "0"][..], 156),
            ("one", &["--slice", "1"], 156),
            ("strict", &["--strict", "--slice", "1"], 156),
            ("no-check", &["--no-check", "--slice", "0"], 0),
        ] {
            let options = export_options(&presets, options);
            compare(
                (&runner, &format!("warning-{route}-{case}")),
                &options,
                &[(route, input)],
                code,
            );
        }
    }
}

#[test]
fn export_keeps_gcode_outside_the_printable_area_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (machine, process) = small_bed();
    let presets = presets(runner.work_dir(), "small", &machine, &process);
    let mesh = stl(&[cube()]);
    let project = plain(&[cube()]);
    for (route, input) in [("in.stl", &mesh), ("in.3mf", &project)] {
        for selection in ["0", "1"] {
            let options = export_options(&presets, &["--slice", selection]);
            let files = compare(
                (&runner, &format!("outside-{route}-{selection}")),
                &options,
                &[(route, input)],
                154,
            );
            assert_eq!(files, ["plate_1.gcode", "result.json"]);
        }
    }
}
