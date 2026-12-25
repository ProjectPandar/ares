//! Inputs and the comparison of both programs' `--outputdir`.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::super::OrcaRunner;
use super::super::plain_multi_support::{export, zip_members, zip_write};
use super::super::{archive_members, compare_archive_members};
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

type Inputs<'a> = &'a [(&'a str, &'a [u8])];

pub(super) fn fixture(path: &str) -> Vec<u8> {
    fs::read(repo_root().join("tests/parity").join(path)).unwrap()
}

fn merge(settings: &mut Value, changes: &Value) {
    for (key, value) in changes.as_object().unwrap() {
        settings[key] = value.clone();
    }
}

pub(super) fn cuboid(min: [f64; 3], size: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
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

pub(super) fn stl(solids: &[Vec<[[f64; 3]; 3]>]) -> Vec<u8> {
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

pub(super) fn plain(objects: &[Vec<[[f64; 3]; 3]>]) -> Vec<u8> {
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
    let mut members = zip_members(&super::super::plain_multi_support::plain());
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

pub(super) fn cube() -> Vec<[[f64; 3]; 3]> {
    cuboid([100.0, 100.0, 0.0], [20.0, 20.0, 10.0])
}

/// Loaded presets with the given machine and process changes.
pub(super) fn presets(root: &Path, name: &str, machine: &Value, process: &Value) -> Vec<String> {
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

fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.ends_with(".gcode"))
        .collect();
    names.sort();
    names
}

/// Runs both programs with `--outputdir out` and compares the exit code,
/// stderr, the result, the files and the archive. The loose G-code is left out:
/// the archive holds the same bytes.
pub(super) fn compare(
    (runner, case): (&OrcaRunner, &str),
    options: &[&str],
    inputs: Inputs<'_>,
    code: i32,
) {
    let base = runner.work_dir().join("object-options").join(case);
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
    let [native_out, ares_out]: [PathBuf; 2] = [&native_dir, &ares_dir].map(|dir| dir.join("out"));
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
    let [native_dir, ares_dir] = [native_dir, ares_dir].map(|dir| dir.display().to_string());
    assert_eq!(
        text(&ares.stderr),
        text(&native.stderr).replace(&native_dir, &ares_dir),
        "stderr of {case}"
    );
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
    if expected.iter().any(|name| name == "x.3mf") {
        let [native, ares] = [&native_out, &ares_out].map(|out| out.join("x.3mf"));
        let members = archive_members(&native);
        if members.iter().any(|(name, _)| name.ends_with(".gcode")) {
            compare_sliced_archives(&native, &ares);
        } else {
            compare_archive_members(&members, &archive_members(&ares), &ares);
        }
    }
}
