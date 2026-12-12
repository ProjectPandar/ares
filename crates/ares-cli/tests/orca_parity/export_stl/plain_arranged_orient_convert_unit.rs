use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::default_placement::{inventory, report};
use super::write_native_presets;
use crate::OrcaRunner;

const CUBE_FACES: [(usize, usize, usize); 12] = [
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
const ORIENT_CONVERT: &[&str] = &["--orient", "1", "--convert-unit"];

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_meter_cube_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-meter-cube",
        &[("plain-meter.3mf", plain_cube_3mf(0.1, None))],
        false,
        ORIENT_CONVERT,
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_inch_cube_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-inch-cube",
        &[("plain-inch.3mf", plain_cube_3mf(1.0, None))],
        false,
        ORIENT_CONVERT,
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_inch_tetra_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-inch-tetra",
        &[("tetra-inch.3mf", plain_tetra_3mf(0.1, None))],
        false,
        ORIENT_CONVERT,
        &["obj_1_tetra.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_meter_tetra_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-meter-tetra",
        &[("tetra-meter.3mf", plain_tetra_3mf(0.01, None))],
        false,
        ORIENT_CONVERT,
        &["obj_1_tetra.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_translated_meter_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-translated-meter",
        &[(
            "plain-meter-t.3mf",
            plain_cube_3mf(0.1, Some([3.0, 4.0, 5.0])),
        )],
        false,
        ORIENT_CONVERT,
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_forced_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-forced",
        &[("plain-meter.3mf", plain_cube_3mf(0.1, None))],
        false,
        &["--orient", "1", "--convert-unit", "--arrange", "1"],
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_convert_unit_multi_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-multi",
        &[("multi-inch.3mf", plain_multi_3mf())],
        false,
        ORIENT_CONVERT,
        &["obj_1_alpha.stl", "obj_2_beta.stl"],
    );
}

#[test]
fn cli_top_level_export_stls_plain_arranged_orient_convert_unit_meter_plural_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-meter-plural",
        &[
            ("plain-meter.3mf", plain_cube_3mf(0.1, None)),
            ("Cube10.stl", box_stl(10.0)),
        ],
        true,
        ORIENT_CONVERT,
        &["obj_1_cube.stl", "obj_2_Cube10.stl"],
    );
}

#[test]
fn cli_top_level_export_stls_plain_arranged_orient_convert_unit_inch_plural_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-inch-plural",
        &[
            ("plain-inch.3mf", plain_cube_3mf(1.0, None)),
            ("Cube10.stl", box_stl(10.0)),
        ],
        true,
        ORIENT_CONVERT,
        &["obj_1_cube.stl", "obj_2_Cube10.stl"],
    );
}

#[test]
fn cli_top_level_export_stls_plain_arranged_orient_convert_unit_inch_tetra_plural_matches_native() {
    compare_arranged_plain_orient_convert(
        "plain-arranged-orient-convert-inch-tetra-plural",
        &[
            ("tetra-inch.3mf", plain_tetra_3mf(0.1, None)),
            ("Cube10.stl", box_stl(10.0)),
        ],
        true,
        ORIENT_CONVERT,
        &["obj_1_tetra.stl", "obj_2_Cube10.stl"],
    );
}

fn compare_arranged_plain_orient_convert(
    label: &str,
    inputs: &[(&str, Vec<u8>)],
    plural: bool,
    extra_args: &[&str],
    expected_names: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for (name, bytes) in inputs {
        fs::write(root.join(name), bytes).unwrap();
    }
    write_native_presets(root);
    let out_dir = if plural { "plurals" } else { "report/stl" };
    let mut expected: Vec<PathBuf> = expected_names
        .iter()
        .map(|name| Path::new(out_dir).join(name))
        .collect();
    let input_args: Vec<String> = inputs
        .iter()
        .map(|(name, _)| format!("../{name}"))
        .collect();
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("{label}-{side}"));
        fs::create_dir_all(dir.join("tmp")).unwrap();
        command
            .current_dir(&dir)
            .env("TMPDIR", dir.join("tmp"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(extra_args);
        if plural {
            command.args(["--outputdir", "report", "--export-stls", "plurals"]);
        } else {
            command.args(["--outputdir", "report", "--export-stl"]);
        }
        command
            .args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
            ])
            .args(&input_args);
        let (status, stderr) = run_process(&mut command, &dir, side == "native");
        assert_eq!(
            status,
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        let files = inventory(&dir);
        (dir, files, stderr)
    };
    let mut orca = Command::new(runner.bin());
    orca.arg("--logfile")
        .arg(root.join(format!("{label}-native.log")));
    let (native, native_files, expected_stderr) = run("native", orca);
    assert_eq!(expected_stderr, b"", "Native stderr");
    if cfg!(target_os = "linux") {
        expected.push("report/result.json".into());
    }
    expected.sort();
    assert_eq!(native_files, expected, "Native inventory");

    let (ares, actual_files, actual_stderr) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual_stderr, expected_stderr, "stderr");
    assert_eq!(actual_files, expected, "complete file inventory");
    for path in &expected {
        let expected = fs::read(native.join(path)).unwrap();
        let actual = fs::read(ares.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(report(&actual), report(&expected), "{path:?}");
        } else {
            assert_eq!(actual.len(), expected.len(), "{path:?}");
            assert_eq!(
                actual.iter().zip(&expected).position(|(a, b)| a != b),
                None,
                "first differing byte in {path:?}"
            );
        }
    }
}

fn tetra_points(scale: f32) -> [[f32; 3]; 4] {
    super::POINT.map(|point| point.map(|value| value * scale))
}

fn cube_points(size: f32) -> Vec<[f32; 3]> {
    [
        [0.0, 0.0, 0.0],
        [size, 0.0, 0.0],
        [size, size, 0.0],
        [0.0, size, 0.0],
        [0.0, 0.0, size],
        [size, 0.0, size],
        [size, size, size],
        [0.0, size, size],
    ]
    .to_vec()
}

fn tetra_faces() -> Vec<(usize, usize, usize)> {
    super::FACE.iter().map(|f| (f[0], f[1], f[2])).collect()
}

fn plain_cube_3mf(size: f32, translation: Option<[f32; 3]>) -> Vec<u8> {
    plain_3mf(
        &[("cube", cube_points(size), CUBE_FACES.to_vec())],
        translation,
    )
}

fn plain_tetra_3mf(scale: f32, translation: Option<[f32; 3]>) -> Vec<u8> {
    plain_3mf(
        &[("tetra", tetra_points(scale).to_vec(), tetra_faces())],
        translation,
    )
}

fn plain_multi_3mf() -> Vec<u8> {
    plain_3mf(
        &[
            ("alpha", tetra_points(0.1).to_vec(), tetra_faces()),
            ("beta", cube_points(20.0), CUBE_FACES.to_vec()),
        ],
        None,
    )
}

type PlainObject<'a> = (&'a str, Vec<[f32; 3]>, Vec<(usize, usize, usize)>);

fn plain_3mf(objects: &[PlainObject<'_>], translation: Option<[f32; 3]>) -> Vec<u8> {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>"#,
    );
    let mut items = String::new();
    for (index, (name, points, faces)) in objects.iter().enumerate() {
        xml += &format!(
            r#"<object id="{}" name="{name}"><mesh><vertices>"#,
            index + 1
        );
        for [x, y, z] in points {
            xml += &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#);
        }
        xml += "</vertices><triangles>";
        for (v1, v2, v3) in faces {
            xml += &format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#);
        }
        xml += "</triangles></mesh></object>";
        if index == 0
            && let Some([tx, ty, tz]) = translation
        {
            items += &format!(
                r#"<item objectid="{}" transform="1 0 0 0 1 0 0 0 1 {tx} {ty} {tz}"/>"#,
                index + 1
            );
        } else {
            items += &format!(r#"<item objectid="{}"/>"#, index + 1);
        }
    }
    xml += &format!("</resources><build>{items}</build></model>");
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
        ("3D/3dmodel.model", xml.as_str()),
    ] {
        zip.start_file(entry, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn box_stl(s: f32) -> Vec<u8> {
    const BOX_FACES: [(usize, usize, usize); 12] = [
        (0, 3, 2),
        (0, 2, 1),
        (4, 6, 7),
        (4, 5, 6),
        (3, 7, 6),
        (0, 4, 7),
        (0, 7, 3),
        (1, 2, 6),
        (1, 6, 5),
        (0, 1, 5),
        (0, 5, 4),
        (3, 6, 2),
    ];
    let points = cube_points(s);
    let mut bytes = Vec::with_capacity(84 + BOX_FACES.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(BOX_FACES.len() as u32).to_le_bytes());
    for (a, b, c) in BOX_FACES {
        for _ in 0..3 {
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
        }
        for index in [a, b, c] {
            for coordinate in points[index] {
                bytes.extend_from_slice(&coordinate.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    bytes
}

fn run_process(command: &mut Command, dir: &Path, native: bool) -> (Option<i32>, Vec<u8>) {
    let mut attempt = 1;
    loop {
        fs::create_dir_all(dir.join("report")).unwrap();
        let Output {
            status,
            stdout,
            stderr,
        } = command.output().unwrap();
        fs::write(dir.with_extension("stdout"), stdout).unwrap();
        fs::write(dir.with_extension("stderr"), &stderr).unwrap();
        let cleanup_abort = status.code().is_none()
            && String::from_utf8_lossy(&stderr)
                .ends_with("boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n");
        if !native || !cleanup_abort || attempt == 5 {
            return (status.code(), stderr);
        }
        let saved = dir.with_file_name(format!(
            "{}-cleanup-abort-{attempt}",
            dir.file_name().unwrap().to_string_lossy()
        ));
        fs::rename(dir, &saved).unwrap();
        for extension in ["stdout", "stderr"] {
            fs::rename(
                dir.with_extension(extension),
                saved.with_extension(extension),
            )
            .unwrap();
        }
        attempt += 1;
    }
}
