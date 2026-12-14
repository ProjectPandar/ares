use std::io::{Cursor, Read, Write};
use std::{fs, path::Path};

use crate::OrcaRunner;
use crate::runner::{native_api_cli::NativeCase, native_stream_case, repo_root};

const UPSTREAM: &[&str] = &[
    "GCode/PreciseSeam.cpp:81-566,570-752,1039-1058",
    "GCode/SeamPlacer.cpp:524-533,687-710,960-980,2131-2147,2206-2208",
    "PrintObjectSlice.cpp:169-174,1798-1810",
];

fn load(variant: &str) -> (String, Vec<u8>, String) {
    let file = format!("{variant}.3mf");
    let digest = include_str!("../../../../tests/parity/saved-precise-seam-volumes/SHA256SUMS")
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(sha, name)| (name == file).then_some(sha))
        .unwrap();
    let project = fs::read(
        repo_root()
            .join(Path::new("tests/parity/saved-precise-seam-volumes"))
            .join(file),
    )
    .unwrap();
    (variant.to_owned(), project, digest.to_owned())
}

fn compare(variant: &str) {
    let (label, project, digest) = load(variant);
    native_stream_case::check(
        ("precise-seam-strong", UPSTREAM),
        &label,
        &project,
        &digest,
        (false, |_, _| {}),
    );
}

/// Strong Center helper crossing the right wall: the seam is the
/// arc-length midpoint of the intersection segment on intersecting layers.
#[test]
fn precise_seam_center_seam_at_segment_midpoint() {
    compare("center");
}

/// Strong Left helper carrying a dormant `wall_loops` setting: the seam is
/// the segment front point, and the dormant setting stays inert.
#[test]
fn precise_seam_left_seam_at_segment_front() {
    compare("dormant");
}

/// Strong Right helper: the seam is the segment back point.
#[test]
fn precise_seam_right_seam_at_segment_back() {
    compare("right");
}

const BELT_PROJECT: &[u8] = include_bytes!("../../../../tests/parity/belt-placement/along.3mf");
const CENTER_PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/saved-precise-seam-volumes/center.3mf");

fn insert_before(text: &str, marker: &str, insertion: &str) -> String {
    let position = text.find(marker).unwrap();
    format!("{}{}{}", &text[..position], insertion, &text[position..])
}

/// The belt fixture with the center fixture's precise-seam modifier volume
/// inserted: the modifier mesh joins the archive, the model gains its
/// component and relationship, and the object gains the modifier part
/// translated onto the cube's right wall. Every other member is verbatim.
fn belt_center_project() -> Vec<u8> {
    let mut center = zip::ZipArchive::new(Cursor::new(CENTER_PROJECT)).unwrap();
    let mut modifier = Vec::new();
    center
        .by_name("3D/Objects/modifier.model")
        .unwrap()
        .read_to_end(&mut modifier)
        .unwrap();
    drop(center);
    let mut archive = zip::ZipArchive::new(Cursor::new(BELT_PROJECT)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let edited = match name.as_str() {
            "3D/3dmodel.model" => {
                let mut text = String::new();
                entry.read_to_string(&mut text).unwrap();
                Some(insert_before(
                    &text,
                    "</components>",
                    "    <component p:path=\"/3D/Objects/modifier.model\" objectid=\"3\" transform=\"1 0 0 0 1 0 0 0 1 -5 0 -4\"/>\n   ",
                ))
            }
            "3D/_rels/3dmodel.model.rels" => {
                let mut text = String::new();
                entry.read_to_string(&mut text).unwrap();
                Some(insert_before(
                    &text,
                    "</Relationships>",
                    "<Relationship Target=\"/3D/Objects/modifier.model\" Id=\"rel-modifier\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>",
                ))
            }
            "Metadata/model_settings.config" => {
                let mut text = String::new();
                entry.read_to_string(&mut text).unwrap();
                Some(insert_before(
                    &text,
                    "\n  </object>",
                    "\n    <part id=\"3\" subtype=\"modifier_part\"><metadata key=\"precise_seam_type\" value=\"precise_seam_center\"/><metadata key=\"name\" value=\"modifier\"/><metadata key=\"matrix\" value=\"1 0 0 -5 0 1 0 0 0 0 1 -4 0 0 0 1\"/></part>",
                ))
            }
            _ => None,
        };
        match edited {
            Some(text) => {
                writer.start_file(&name, options).unwrap();
                writer.write_all(text.as_bytes()).unwrap();
            }
            None => writer.raw_copy_file(entry).unwrap(),
        }
    }
    writer
        .start_file("3D/Objects/modifier.model", options)
        .unwrap();
    writer.write_all(&modifier).unwrap();
    writer.finish().unwrap().into_inner()
}

/// Strong Center helper on a belt printer: the helper slices in the
/// belt-rotated frame and the seam lands on the rotated right wall.
#[test]
fn precise_seam_center_helper_on_belt_printer_matches_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let project = belt_center_project();
    let case = NativeCase::slice_live(&runner, &project, "precise-seam-center-belt-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}
