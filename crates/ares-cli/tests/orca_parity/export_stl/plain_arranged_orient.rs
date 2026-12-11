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

const PLAIN: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-plain-raw/plain.3mf");
const MULTI: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-plain-raw/multi.3mf");

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_tetra_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient-tetra",
        &[("tetra.3mf", plain_tetra_3mf(None))],
        false,
        &["--orient", "1"],
        &["obj_1_tetra.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_forced_tetra_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient-forced-tetra",
        &[("tetra.3mf", plain_tetra_3mf(None))],
        false,
        &["--orient", "1", "--arrange", "1"],
        &["obj_1_tetra.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_cube_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient-cube",
        &[("plain.3mf", PLAIN.to_vec())],
        false,
        &["--orient", "1"],
        &["obj_1_cube.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_multi_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient-multi",
        &[("multi.3mf", MULTI.to_vec())],
        false,
        &["--orient", "1"],
        &["obj_1_beta.stl", "obj_2_alpha.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient2_tower_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient2-tower",
        &[(
            "tower3mf.3mf",
            plain_3mf("tower", [10.0, 10.0, 120.0], None),
        )],
        false,
        &["--orient", "2"],
        &["obj_1_tower.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_plain_arranged_orient_translated_tetra_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient-translated-tetra",
        &[("ttetra.3mf", plain_tetra_3mf(Some([30.0, 40.0, 0.0])))],
        false,
        &["--orient", "1"],
        &["obj_1_tetra.stl"],
    );
}

#[test]
fn cli_top_level_export_stls_plain_arranged_orient_plural_tetra_matches_native() {
    compare_plain_arranged_orient(
        "plain-arranged-orient-plural-tetra",
        &[
            ("tetra.3mf", plain_tetra_3mf(None)),
            ("Cube10.stl", box_stl()),
        ],
        true,
        &["--orient", "1"],
        &["obj_1_Cube10.stl", "obj_2_tetra.stl"],
    );
}

fn compare_plain_arranged_orient(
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

fn plain_tetra_3mf(translation: Option<[f32; 3]>) -> Vec<u8> {
    let points = [
        [1.0, 2.0, 3.0],
        [11.0, 2.0, 3.0],
        [1.0, 12.0, 3.0],
        [1.0, 2.0, 13.0],
    ];
    let faces = [(0, 2, 1), (0, 1, 3), (1, 2, 3), (2, 0, 3)];
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>"#,
    );
    xml += r#"<object id="1" name="tetra"><mesh><vertices>"#;
    for [x, y, z] in points {
        xml += &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#);
    }
    xml += "</vertices><triangles>";
    for (v1, v2, v3) in faces {
        xml += &format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#);
    }
    xml += "</triangles></mesh></object>";
    let item = match translation {
        Some([tx, ty, tz]) => {
            format!(r#"<item objectid="1" transform="1 0 0 0 1 0 0 0 1 {tx} {ty} {tz}"/>"#)
        }
        None => r#"<item objectid="1"/>"#.to_owned(),
    };
    xml += &format!("</resources><build>{item}</build></model>");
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

fn plain_3mf(name: &str, size: [f32; 3], translation: Option<[f32; 3]>) -> Vec<u8> {
    let unit = [
        (0.0, 0.0, 0.0),
        (1.0, 0.0, 0.0),
        (1.0, 1.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.0, 0.0, 1.0),
        (1.0, 0.0, 1.0),
        (1.0, 1.0, 1.0),
        (0.0, 1.0, 1.0),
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
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>"#,
    );
    xml += &format!(r#"<object id="1" name="{name}"><mesh><vertices>"#);
    for (x, y, z) in unit {
        xml += &format!(
            r#"<vertex x="{}" y="{}" z="{}"/>"#,
            x * size[0],
            y * size[1],
            z * size[2]
        );
    }
    xml += "</vertices><triangles>";
    for (v1, v2, v3) in faces {
        xml += &format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#);
    }
    xml += "</triangles></mesh></object>";
    let item = match translation {
        Some([tx, ty, tz]) => {
            format!(r#"<item objectid="1" transform="1 0 0 0 1 0 0 0 1 {tx} {ty} {tz}"/>"#)
        }
        None => r#"<item objectid="1"/>"#.to_owned(),
    };
    xml += &format!("</resources><build>{item}</build></model>");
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

fn box_stl() -> Vec<u8> {
    let s = 10.0;
    let o = [0.0, 0.0, 0.0];
    let x = [s, 0.0, 0.0];
    let y = [0.0, s, 0.0];
    let z = [0.0, 0.0, s];
    let xy = [s, s, 0.0];
    let xz = [s, 0.0, s];
    let yz = [0.0, s, s];
    let xyz = [s, s, s];
    let facets: [[[f32; 3]; 3]; 12] = [
        [o, y, xy],
        [o, xy, x],
        [z, xyz, yz],
        [z, xz, xyz],
        [y, yz, xyz],
        [o, z, yz],
        [o, yz, y],
        [x, xy, xyz],
        [x, xyz, xz],
        [o, x, xz],
        [o, xz, z],
        [y, xyz, xy],
    ];
    let mut bytes = Vec::with_capacity(84 + facets.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(facets.len() as u32).to_le_bytes());
    for facet in facets {
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        for vertex in facet {
            for coordinate in vertex {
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
