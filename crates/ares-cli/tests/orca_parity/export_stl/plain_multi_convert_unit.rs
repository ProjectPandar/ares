use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
    process::{Command, Output},
};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::default_placement::{inventory, report};
use super::write_native_presets;
use crate::OrcaRunner;

type PlainObject<'a> = (&'a str, f32, Option<(f32, f32, f32)>);

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_meter_big_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-meter-big",
        &[("alpha", 0.1, None), ("beta", 20.0, None)],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_inch_big_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-inch-big",
        &[("alpha", 1.0, None), ("beta", 20.0, None)],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_meter_inch_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-meter-inch",
        &[("alpha", 0.1, None), ("beta", 1.0, None)],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_meter_boundary_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-boundary-low",
        &[("alpha", 0.2, None), ("beta", 20.0, None)],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_inch_boundary_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-boundary-high",
        &[("alpha", 1.0, None), ("beta", 2.0, None)],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_none_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-none",
        &[("alpha", 10.0, None), ("beta", 20.0, None)],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_translated_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-translated",
        &[
            ("alpha", 0.1, Some((10.0, 20.0, 0.0))),
            ("beta", 20.0, Some((0.0, 30.0, 0.0))),
        ],
        &["alpha", "beta"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_multi_convert_unit_empty_name_matches_native() {
    compare_plain_multi_convert_unit(
        "plain-multi-convert-empty-name",
        &[("", 0.1, None), ("beta", 20.0, None)],
        &["Object_1", "beta"],
    );
}

fn compare_plain_multi_convert_unit(label: &str, objects: &[PlainObject<'_>], stems: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("Plain.3mf"), plain_3mf_multi(objects)).unwrap();
    write_native_presets(root);
    let mut expected: Vec<std::path::PathBuf> = stems
        .iter()
        .enumerate()
        .map(|(index, stem)| Path::new("report/stl").join(format!("obj_{}_{stem}.stl", index + 1)))
        .collect();
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("{label}-{side}"));
        fs::create_dir_all(dir.join("tmp")).unwrap();
        command
            .current_dir(&dir)
            .env("TMPDIR", dir.join("tmp"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--outputdir", "report", "--export-stl"])
            .args(["--convert-unit", "--arrange", "0"])
            .args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
                "../Plain.3mf",
            ]);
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

fn plain_3mf_multi(objects: &[PlainObject<'_>]) -> Vec<u8> {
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
    let mut items = String::new();
    for (index, (name, size, translation)) in objects.iter().enumerate() {
        let id = index + 1;
        xml += &format!(r#"<object id="{id}" name="{name}"><mesh><vertices>"#);
        for (x, y, z) in unit {
            xml += &format!(
                r#"<vertex x="{}" y="{}" z="{}"/>"#,
                x * size,
                y * size,
                z * size
            );
        }
        xml += "</vertices><triangles>";
        for (v1, v2, v3) in faces {
            xml += &format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#);
        }
        xml += "</triangles></mesh></object>";
        match translation {
            Some((tx, ty, tz)) => {
                items += &format!(
                    r#"<item objectid="{id}" transform="1 0 0 0 1 0 0 0 1 {tx} {ty} {tz}"/>"#
                );
            }
            None => items += &format!(r#"<item objectid="{id}"/>"#),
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
