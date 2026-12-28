use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::process::Command;

use ares_core::{ConfigOverrides, PlaterSession};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, golden, runner::repo_root};

const BASE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const SHAPE: &str = r#"      <slic3rpe:shape filepath="shape.svg" filepath3mf="3D/Objects/shape.svg" scale="1.5" unhealed="1" depth="2.25" use_surface="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#;
const TEXT: &str = r#"      <slic3rpe:text text="Hello &amp; world" style_name="My Style" font_descriptor="SomeFont.ttf" font_descriptor_type="file_name" char_gap="-1" line_gap="2" line_height="7.5" boldness="0.25" skew="0.5" per_glyph="1" horizontal="left" vertical="top" collection="3" family="DejaVu Sans" face_name="Book" style="normal" weight="bold"/>"#;
const MIN_SHAPE: &str = r#"      <slic3rpe:shape scale="1" depth="10"/>"#;
const MIN_TEXT: &str =
    r#"      <slic3rpe:text text="Plain" style_name="" font_descriptor="" line_height="10"/>"#;
const SVG: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><rect x=\"1\" y=\"1\" width=\"8\" height=\"8\"/></svg>\n";

#[test]
fn saved_emboss_text_shapes_load_and_slice_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("input.3mf"), emboss_fixture()).unwrap();
    let native_dir = root.join("native-slice");
    fs::create_dir_all(&native_dir).unwrap();
    let native = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(root)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--slice", "0", "--outputdir"])
            .arg(&native_dir)
            .arg(root.join("input.3mf")),
    );
    assert!(
        native.status.success(),
        "Native slice failed in {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares_dir = root.join("ares-slice");
    fs::create_dir_all(&ares_dir).unwrap();
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args(["--slice", "0", "--outputdir"])
        .arg(&ares_dir)
        .arg(root.join("input.3mf"))
        .output()
        .unwrap();
    assert!(
        ares.status.success(),
        "Ares slice failed in {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_gcode = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_dir.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("saved slice differs in {root:?}: {error}"));
}

#[test]
fn saved_emboss_text_shapes_export_and_round_trip_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let variants = [
        ("full", emboss_fixture()),
        ("text-only", fixture(None, Some(TEXT), false, false)),
        (
            "defaults",
            fixture(Some(MIN_SHAPE), Some(MIN_TEXT), false, false),
        ),
        ("rotated", fixture(Some(SHAPE), Some(TEXT), true, true)),
    ];
    for (name, bytes) in variants {
        fs::write(root.join("input.3mf"), bytes).unwrap();
        let path = root.join("export.3mf");
        if path.exists() {
            fs::remove_file(&path).unwrap();
        }
        let invoke = |bin: &Path| {
            crate::runner::native_command::output(
                Command::new(bin)
                    .current_dir(root)
                    .env_remove("DISPLAY")
                    .env_remove("WAYLAND_DISPLAY")
                    .args([
                        "--arrange",
                        "0",
                        "--orient",
                        "0",
                        "--export-3mf",
                        "export.3mf",
                        "input.3mf",
                    ]),
            )
        };
        let native = invoke(runner.bin());
        assert!(
            native.status.success(),
            "Native export {name} failed in {root:?}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let expected = archive_members(&path);
        fs::remove_file(&path).unwrap();
        let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
        assert!(
            ares.status.success(),
            "Ares export {name} failed in {root:?}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        compare_archive_members(&expected, &archive_members(&path), &path);
        if name == "full" {
            fs::copy(&path, root.join("ares-export.3mf")).unwrap();
            let native_reslice = run_slice(runner.bin(), root, "ares-export.3mf", "native-reslice");
            let ares_reslice = run_slice(
                Path::new(env!("CARGO_BIN_EXE_ares")),
                root,
                "ares-export.3mf",
                "ares-reslice",
            );
            golden::compare_ordered_bytes_generator_only(&native_reslice, &ares_reslice).unwrap();
        }
    }
}

#[test]
fn scene_saved_emboss_text_shapes_round_trip_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let variants = [
        ("full", emboss_fixture()),
        ("text-only", fixture(None, Some(TEXT), false, false)),
    ];
    for (name, input) in variants {
        let dir = root.join(format!("scene-{name}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("input.3mf"), &input).unwrap();

        let native_reference = native_export(&runner, &dir, "input.3mf", "native-reference");
        write_archive(&dir.join("native-reference.3mf"), &native_reference);
        let reference_reexport = native_export(
            &runner,
            &dir,
            "native-reference.3mf",
            "native-reference-reexport",
        );

        let saved = PlaterSession::load(input.clone())
            .unwrap()
            .save_project(&ConfigOverrides::default())
            .unwrap_or_else(|error| panic!("scene save {name} in {dir:?}: {error}"));
        fs::write(dir.join("saved.3mf"), &saved).unwrap();
        let native_saved = native_export(&runner, &dir, "saved.3mf", "native-saved");
        compare_archive_members(&reference_reexport, &native_saved, &dir.join("saved.3mf"));

        let direct =
            ares_core::export_project_3mf(&ares_core::load_project(&input).unwrap()).unwrap();
        fs::write(dir.join("direct.3mf"), &direct).unwrap();
        compare_archive_members(
            &archive_members(&dir.join("saved.3mf")),
            &archive_members(&dir.join("direct.3mf")),
            &dir.join("direct.3mf"),
        );

        let web = ares_wasm::PlaterSession::from_bytes(input.clone(), "input.3mf".into())
            .unwrap()
            .save_project(None)
            .unwrap();
        fs::write(dir.join("web.3mf"), &web).unwrap();
        compare_archive_members(
            &archive_members(&dir.join("saved.3mf")),
            &archive_members(&dir.join("web.3mf")),
            &dir.join("web.3mf"),
        );

        let resaved = PlaterSession::load(saved.clone())
            .unwrap()
            .save_project(&ConfigOverrides::default())
            .unwrap();
        fs::write(dir.join("resaved.3mf"), &resaved).unwrap();
        let native_resaved = native_export(&runner, &dir, "resaved.3mf", "native-resaved");
        write_archive(&dir.join("native-saved.3mf"), &native_saved);
        let native_saved_reexport =
            native_export(&runner, &dir, "native-saved.3mf", "native-saved-reexport");
        compare_archive_members(
            &native_saved_reexport,
            &native_resaved,
            &dir.join("resaved.3mf"),
        );

        let native_gcode = run_slice(runner.bin(), &dir, "saved.3mf", "native-slice");
        let ares_gcode = run_slice(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &dir,
            "saved.3mf",
            "ares-slice",
        );
        golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode).unwrap();
    }
}

fn run_slice(bin: &Path, root: &Path, input: &str, dir: &str) -> Vec<u8> {
    let output_dir = root.join(dir);
    fs::create_dir_all(&output_dir).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(root)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--slice", "0", "--outputdir"])
            .arg(&output_dir)
            .arg(root.join(input)),
    );
    assert!(
        output.status.success(),
        "slice of {input} by {bin:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(output_dir.join("plate_1.gcode")).unwrap()
}

fn native_export(
    runner: &OrcaRunner,
    root: &Path,
    input: &str,
    label: &str,
) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::copy(root.join(input), cwd.join("input.3mf")).unwrap();
    let result = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "Native export failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}

fn write_archive(path: &Path, members: &[(String, Vec<u8>)]) {
    let mut writer = ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in members {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
}

fn emboss_fixture() -> Vec<u8> {
    fixture(Some(SHAPE), Some(TEXT), true, false)
}

fn fixture(shape: Option<&str>, text: Option<&str>, svg: bool, rotate: bool) -> Vec<u8> {
    let bytes = fs::read(repo_root().join(BASE)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" && rotate {
            let xml = String::from_utf8(bytes).unwrap().replace(
                r#"transform="1 0 0 0 1 0 0 0 1 110 110 0""#,
                r#"transform="0 1 0 -1 0 0 0 0 1 110 110 0""#,
            );
            bytes = xml.into_bytes();
        }
        if name == "Metadata/model_settings.config" {
            if svg {
                writer
                    .start_file(
                        "3D/Objects/shape.svg",
                        SimpleFileOptions::default()
                            .compression_method(zip::CompressionMethod::Deflated),
                    )
                    .unwrap();
                writer.write_all(SVG).unwrap();
            }
            let mut xml = String::from_utf8(bytes).unwrap();
            if let Some(shape) = shape {
                let first = xml.find("<mesh_stat").unwrap();
                xml.insert_str(first, &format!("{shape}\n"));
            }
            if let Some(text) = text {
                let second_part = xml.find(r#"<part id="2""#).unwrap();
                let second = xml[second_part..].find("<mesh_stat").unwrap() + second_part;
                xml.insert_str(second, &format!("{text}\n"));
            }
            bytes = xml.into_bytes();
        }
        writer
            .start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
