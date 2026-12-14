use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
    path::Path,
};

use super::super::cli_no_check::run;
use super::{PROJECT, compare, outputs};
use crate::{artifacts, runner::OrcaRunner};

#[test]
fn plain_3mf_slice_arranges_single_cube_like_native() {
    verify(&cube_3mf(), "0", &[], true);
}

#[test]
fn plain_3mf_slice_forced_arrange_matches_native() {
    verify(&cube_3mf(), "0", &["--arrange", "1"], true);
}

#[test]
fn plain_3mf_slice_one_forced_arrange_matches_native() {
    // The selected-plate replacement route admits only flattened preset
    // documents (no `inherits` parent in the loaded bundle).
    verify_loaded(
        &cube_3mf(),
        "1",
        &["--arrange", "1"],
        Preset::Fixtures,
        &["plate_1.gcode"],
    );
}

#[test]
fn plain_3mf_slice_arranges_bar_like_native() {
    verify(
        &plain_3mf(&[(1, "bar", (30, 10, 10), (0, 0, 0))], &[(1, None)]),
        "0",
        &[],
        true,
    );
}

#[test]
fn plain_3mf_slice_arranges_two_objects_like_native() {
    verify(
        &plain_3mf(
            &[
                (1, "cubeA", (10, 10, 10), (0, 0, 0)),
                (2, "cubeB", (10, 10, 10), (20, 0, 0)),
            ],
            &[(1, None), (2, None)],
        ),
        "0",
        &[],
        true,
    );
}

#[test]
fn plain_3mf_slice_grounds_object_above_bed_like_native() {
    verify(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (0, 0, 5))], &[(1, None)]),
        "0",
        &[],
        true,
    );
}

#[test]
fn plain_3mf_slice_grounds_sunk_object_like_native() {
    verify(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (0, 0, -5))], &[(1, None)]),
        "0",
        &[],
        true,
    );
}

#[test]
fn plain_3mf_slice_arrange_zero_keeps_vertex_offset_pose_like_native() {
    verify(
        &plain_3mf(&[(1, "cube", (10, 10, 10), (50, 60, 0))], &[(1, None)]),
        "0",
        &["--arrange", "0"],
        true,
    );
}

#[test]
fn plain_3mf_slice_arrange_zero_keeps_build_transform_pose_like_native() {
    verify(
        &plain_3mf(
            &[(1, "cube", (10, 10, 10), (0, 0, 0))],
            &[(1, Some("1 0 0 0 1 0 0 0 1 50 60 0"))],
        ),
        "0",
        &["--arrange", "0"],
        true,
    );
}

// bbs_3mf.cpp:4464-4472 leaves the instance at identity for a build matrix
// whose linear part is singular or that holds a non-finite value.
#[test]
fn plain_3mf_slice_uses_identity_for_singular_build_matrix_like_native() {
    verify(
        &plain_3mf(
            &[(1, "cube", (10, 10, 10), (0, 0, 0))],
            &[(1, Some("0 0 0 0 1 0 0 0 1 60 70 7"))],
        ),
        "0",
        &[],
        true,
    );
}

#[test]
fn plain_3mf_slice_uses_identity_for_nonfinite_build_matrix_like_native() {
    verify(
        &plain_3mf(
            &[(1, "cube", (10, 10, 10), (0, 0, 0))],
            &[(1, Some("1e400 0 0 0 1 0 0 0 1 60 70 7"))],
        ),
        "0",
        &[],
        true,
    );
}

#[test]
fn saved_3mf_slice_keeps_saved_pose_like_native() {
    verify(PROJECT, "1", &[], false);
}

type ObjectSpec = (u32, &'static str, (i32, i32, i32), (i32, i32, i32));

fn cube_3mf() -> Vec<u8> {
    plain_3mf(&[(1, "cube", (10, 10, 10), (0, 0, 0))], &[(1, None)])
}

pub(super) fn plain_3mf(objects: &[ObjectSpec], items: &[(u32, Option<&str>)]) -> Vec<u8> {
    let mut objects_xml = String::new();
    for &(id, name, (sx, sy, sz), (ox, oy, oz)) in objects {
        let vertices = [
            (ox, oy, oz),
            (ox + sx, oy, oz),
            (ox + sx, oy + sy, oz),
            (ox, oy + sy, oz),
            (ox, oy, oz + sz),
            (ox + sx, oy, oz + sz),
            (ox + sx, oy + sy, oz + sz),
            (ox, oy + sy, oz + sz),
        ];
        let faces = [
            (0, 2, 1),
            (0, 3, 2),
            (4, 5, 6),
            (4, 6, 7),
            (0, 1, 5),
            (0, 5, 4),
            (1, 2, 6),
            (1, 6, 5),
            (2, 3, 7),
            (2, 7, 6),
            (3, 0, 4),
            (3, 4, 7),
        ];
        objects_xml.push_str(&format!(
            "<object id=\"{id}\" name=\"{name}\"><mesh><vertices>{}</vertices><triangles>{}</triangles></mesh></object>",
            vertices
                .iter()
                .map(|(x, y, z)| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
                .collect::<String>(),
            faces
                .iter()
                .map(|(a, b, c)| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
                .collect::<String>(),
        ));
    }
    let items_xml = items
        .iter()
        .map(|(id, transform)| match transform {
            Some(transform) => format!("<item objectid=\"{id}\" transform=\"{transform}\"/>"),
            None => format!("<item objectid=\"{id}\"/>"),
        })
        .collect::<String>();
    let model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" \
         xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\
         <resources>{objects_xml}</resources><build>{items_xml}</build></model>"
    );
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?> \
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"> \
        <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" \
        Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>";
    let types = "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"> \
        <Default ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\" \
        Extension=\"model\"/><Default \
        ContentType=\"application/vnd.openxmlformats-package.relationships+xml\" \
        Extension=\"rels\"/></Types>";
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, content) in [
        ("[Content_Types].xml", types),
        ("_rels/.rels", rels),
        ("3D/3dmodel.model", model.as_str()),
    ] {
        archive.start_file(name, options).unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[derive(Clone, Copy)]
enum Preset {
    Stock,
    Fixtures,
    None,
}

#[test]
fn plain_3mf_slice_arranges_overflow_like_native() {
    verify_loaded(
        &plain_3mf(
            &[
                (1, "cubeA", (150, 150, 10), (0, 0, 0)),
                (2, "cubeB", (150, 150, 10), (0, 0, 0)),
                (3, "cubeC", (150, 150, 10), (0, 0, 0)),
            ],
            &[(1, None), (2, None), (3, None)],
        ),
        "0",
        &[],
        Preset::Stock,
        &["plate_1.gcode", "plate_2.gcode", "plate_3.gcode"],
    );
}

fn verify(input: &[u8], selection: &str, extra: &[&str], loaded: bool) {
    let preset = if loaded { Preset::Stock } else { Preset::None };
    verify_loaded(input, selection, extra, preset, &["plate_1.gcode"]);
}

fn verify_loaded(input: &[u8], selection: &str, extra: &[&str], preset: Preset, names: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("plain-3mf-slice-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join("plain.3mf");
    fs::write(&input_path, input).unwrap();
    let mut argv: Vec<OsString> = ["--slice", selection, "--outputdir", "out"]
        .into_iter()
        .chain(extra.iter().copied())
        .map(OsString::from)
        .collect();
    if !matches!(preset, Preset::None) {
        let (machine, process, filament) = if matches!(preset, Preset::Stock) {
            let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
            (
                profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
                profiles.join("process/0.20mm Standard @BBL X1C.json"),
                profiles.join("filament/Bambu PLA Basic @BBL X1C.json"),
            )
        } else {
            let fixture = crate::load_settings_3mf::load_settings_3mf_fixture;
            (
                fixture("machine.json"),
                fixture("process.json"),
                fixture("compatible-filament-0.json"),
            )
        };
        argv.extend([
            "--load-settings".into(),
            format!("{};{}", machine.display(), process.display()).into(),
            "--load-filaments".into(),
            filament.into_os_string(),
        ]);
    }
    argv.push(input_path.into_os_string());
    let mut references = Vec::new();
    for (name, bin) in [
        ("native", runner.bin().as_path()),
        ("native-replay", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir(root.join("cwd")).unwrap();
        let result = run(bin, &root, name, &argv);
        let work = root.join(name).join("cwd");
        assert_eq!(
            result.status.code(),
            Some(0),
            "{work:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let result = outputs(&work, true, names);
        if let Some(native) = references.first() {
            compare(native, &result, name == "native-replay", &root);
        }
        references.push(result);
    }
}
