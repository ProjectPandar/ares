use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Write},
};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::default_placement::{inventory, report};
use super::plain_raw::compare_plain_route;
use super::raw_single_matrix::cuboid;
use super::write_native_presets;
use crate::OrcaRunner;

const RAW: &[&str] = &["--arrange", "0"];
const ARRANGED: &[&str] = &["--arrange", "1"];
const ORIENT: &[&str] = &["--orient", "1", "--arrange", "0"];

#[test]
fn cli_top_level_export_stl_plain_multivolume_raw_matches_native() {
    compare_plain_route(
        "plain-multivolume-raw",
        &[("multi.3mf", multivolume_3mf())],
        (false, RAW),
        &["obj_1_Object_1.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_multivolume_arranged_matches_native() {
    compare_plain_route(
        "plain-multivolume-arranged",
        &[("multi.3mf", multivolume_3mf())],
        (false, ARRANGED),
        &["obj_1_Object_1.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_multivolume_orient_matches_native() {
    compare_plain_route(
        "plain-multivolume-orient",
        &[("multi.3mf", multivolume_3mf())],
        (false, ORIENT),
        &["obj_1_Object_1.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_printable_zero_raw_matches_native() {
    compare_plain_route(
        "plain-printable0-raw",
        &[("printable.3mf", cube_3mf(r#"printable="0""#, None))],
        (false, RAW),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_printable_zero_arranged_matches_native() {
    compare_plain_route(
        "plain-printable0-arranged",
        &[("printable.3mf", cube_3mf(r#"printable="0""#, None))],
        (false, ARRANGED),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stls_plain_printable_zero_arranged_matches_native() {
    compare_plain_route(
        "plain-printable0-arranged-plural",
        &[("printable.3mf", cube_3mf(r#"printable="0""#, None))],
        (true, ARRANGED),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_printable_zero_orient_matches_native() {
    compare_plain_route(
        "plain-printable0-orient",
        &[("printable.3mf", cube_3mf(r#"printable="0""#, None))],
        (false, ORIENT),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_auto_drop_zero_raw_matches_native() {
    compare_plain_route(
        "plain-autodrop0-raw",
        &[(
            "autodrop.3mf",
            cube_3mf(r#"auto_drop="0""#, Some("1 0 0 0 1 0 0 0 1 0 0 5.25")),
        )],
        (false, RAW),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_auto_drop_zero_arranged_matches_native() {
    compare_plain_route(
        "plain-autodrop0-arranged",
        &[("autodrop.3mf", cube_3mf(r#"auto_drop="0""#, None))],
        (false, ARRANGED),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_auto_drop_zero_orient_matches_native() {
    compare_plain_route(
        "plain-autodrop0-orient",
        &[(
            "autodrop.3mf",
            cube_3mf(r#"auto_drop="0""#, Some("1 0 0 0 1 0 0 0 1 0 0 5.25")),
        )],
        (false, ORIENT),
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_slice_zero_printable_zero_twice_reports_unrotated_empty_volume_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("plain-printable0-twice");
    let input = cube_3mf(r#"printable="0""#, None);
    let args = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "printable.3mf",
        "printable.3mf",
    ];
    let mut outputs = Vec::new();
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", std::path::Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let dir = root.join(side);
        fs::create_dir_all(dir.join("out")).unwrap();
        write_native_presets(&dir);
        fs::write(dir.join("printable.3mf"), &input).unwrap();
        let output = Command::new(bin)
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args)
            .output()
            .unwrap();
        outputs.push((dir, output));
    }
    let (native_dir, native) = &outputs[0];
    let (ares_dir, ares) = &outputs[1];
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(ares_dir), inventory(native_dir), "{root:?}");
    assert_eq!(
        report(&fs::read(ares_dir.join("out/result.json")).unwrap()),
        report(&fs::read(native_dir.join("out/result.json")).unwrap()),
        "{root:?}"
    );
}

fn multivolume_3mf() -> Vec<u8> {
    let mut resources = cube_object(1, Some("cube"));
    resources.push_str(
        r#"<object id="2" type="model"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/><component objectid="1" transform="1 0 0 0 1 0 0 0 1 20 0 0"/></components></object>"#,
    );
    package(&resources, r#"<item objectid="2"/>"#)
}

fn cube_3mf(attributes: &str, transform: Option<&str>) -> Vec<u8> {
    let item = match transform {
        Some(transform) => format!(r#"<item objectid="1" {attributes} transform="{transform}"/>"#),
        None => format!(r#"<item objectid="1" {attributes}/>"#),
    };
    package(&cube_object(1, Some("cube")), &item)
}

fn cube_object(id: usize, name: Option<&str>) -> String {
    let (vertices, faces) = cuboid([0.0; 3], [10.0; 3]);
    let name = name.map_or_else(String::new, |name| format!(r#" name="{name}""#));
    let mut object = format!(r#"<object id="{id}"{name} type="model"><mesh><vertices>"#);
    for [x, y, z] in vertices {
        object.push_str(&format!(r#"<vertex x="{x:.6}" y="{y:.6}" z="{z:.6}"/>"#));
    }
    object.push_str("</vertices><triangles>");
    for [v1, v2, v3] in faces {
        object.push_str(&format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#));
    }
    object.push_str("</triangles></mesh></object>");
    object
}

fn package(resources: &str, build_items: &str) -> Vec<u8> {
    let model = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>{resources}</resources><build>{build_items}</build></model>"#
    );
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (entry, body) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml" Extension="model"/><Default ContentType="application/vnd.openxmlformats-package.relationships+xml" Extension="rels"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", model.as_str()),
    ] {
        zip.start_file(entry, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
