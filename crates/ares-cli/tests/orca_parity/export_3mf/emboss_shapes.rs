use std::fs;
use std::io::{Cursor, Read, Write};
use std::process::Command;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::{OrcaRunner, golden, runner::repo_root};

const BASE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const SHAPE: &str = r#"      <slic3rpe:shape filepath="shape.svg" filepath3mf="3D/Objects/shape.svg" scale="1.5" unhealed="1" depth="2.25" use_surface="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#;
const TEXT: &str = r#"      <slic3rpe:text text="Hello &amp; world" style_name="My Style" font_descriptor="SomeFont.ttf" font_descriptor_type="file_name" char_gap="-1" line_gap="2" line_height="7.5" boldness="0.25" skew="0.5" per_glyph="1" horizontal="left" vertical="top" collection="3" family="DejaVu Sans" face_name="Book" style="normal" weight="bold"/>"#;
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
    let native = Command::new(runner.bin())
        .current_dir(root)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--slice", "0", "--outputdir"])
        .arg(&native_dir)
        .arg(root.join("input.3mf"))
        .output()
        .unwrap();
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

fn emboss_fixture() -> Vec<u8> {
    let bytes = fs::read(repo_root().join(BASE)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/model_settings.config" {
            writer
                .start_file(
                    "3D/Objects/shape.svg",
                    SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )
                .unwrap();
            writer.write_all(SVG).unwrap();
            let mut xml = String::from_utf8(bytes).unwrap();
            let first = xml.find("<mesh_stat").unwrap();
            xml.insert_str(first, &format!("{SHAPE}\n"));
            let second_part = xml.find(r#"<part id="2""#).unwrap();
            let second = xml[second_part..].find("<mesh_stat").unwrap() + second_part;
            xml.insert_str(second, &format!("{TEXT}\n"));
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
