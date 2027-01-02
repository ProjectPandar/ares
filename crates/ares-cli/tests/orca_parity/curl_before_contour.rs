//! Curled-perimeter estimation uses pre-Z-contour perimeters
//! (`Print.cpp:3538` before `:3584`, `SupportSpotsGenerator.cpp:141-196`,
//! `ExtrusionProcessor.hpp:219-278`). On a ZAA project the contoured outer
//! wall carries extra points; feeding those to the annotation and curvature
//! windows changes the curled heights, then the overhang fan overlap and the
//! segmented extrusion E lengths.
//!
//! The mesh is `resources/handy_models/3DBenchy.drc`; the small archive is
//! the original project's settings with an empty mesh placeholder.

use std::io::{Cursor, Read, Write};

use ares_core::{ModelFileDecisions, export_project_3mf, finish_model_file, read_model_file};
use sha2::Digest;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn project_bytes() -> Vec<u8> {
    let template =
        include_bytes!("../../../../tests/parity/todo846-curl-before-contour/project.3mf");
    assert_eq!(
        hex(&sha2::Sha256::digest(template)),
        "64da07b7aaee2e4a3e9d73eeadb5ef69e78292f3a5db29d9aa53e2203f543c19",
        "settings template digest"
    );
    let mut template_archive = zip::ZipArchive::new(Cursor::new(template)).unwrap();
    let mut settings = Vec::new();
    template_archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_end(&mut settings)
        .unwrap();
    let drc = std::fs::read(
        crate::runner::repo_root().join("OrcaSlicer/resources/handy_models/3DBenchy.drc"),
    )
    .unwrap();
    let loaded = read_model_file("3DBenchy.drc", &drc).unwrap();
    let project =
        finish_model_file(loaded, ModelFileDecisions::default(), 0.0, [102.5, 127.5]).unwrap();
    let exported = export_project_3mf(&project).unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(exported)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let compression = entry.compression();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let content = if name == "Metadata/project_settings.config" {
            settings.clone()
        } else {
            bytes
        };
        writer
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(compression),
            )
            .unwrap();
        writer.write_all(&content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn curl_estimation_uses_pre_contour_perimeters() {
    let project = project_bytes();
    let digest = hex(&sha2::Sha256::digest(&project));
    crate::runner::native_stream_case::check(
        (
            "todo846-curl-before-contour",
            &[
                "Print.cpp:3538",
                "Print.cpp:3584",
                "SupportSpotsGenerator.cpp:141-196",
                "ExtrusionProcessor.hpp:219-278",
            ],
        ),
        "project",
        &project,
        &digest,
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "G1 X96.128 Y133.125 E.00302"),
                "native must keep the segmented quantized outer-wall E on the ZAA layer"
            );
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "G1 X96.123 Y133.13 E.00302"),
                "native must keep the second segmented quantized outer wall"
            );
        }),
    );
}
