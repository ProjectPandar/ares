use std::io::{Cursor, Read, Write};

use super::fixtures::run_matrix;

const BOTH_PLATES_IMAGES: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-many-plates/images-on-both-plates.3mf");
const COVER_FILES: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-many-plates/cover-files.3mf");
const SINGLE_PLATE: &[u8] =
    include_bytes!("../../../../../../tests/parity/ordered-brim-owner/ids-rev.3mf");

fn patch_model_versions(xml: &str, application: &str, orca_tag: Option<&str>) -> String {
    let mut out = String::with_capacity(xml.len() + 64);
    let mut emitted_orca = false;
    for line in xml.split_inclusive('\n') {
        if line.contains("<metadata name=\"Application\">") {
            out.push_str(&format!(
                " <metadata name=\"Application\">{application}</metadata>\n"
            ));
        } else if line.contains("<metadata name=\"OrcaSlicer\">") {
            if let Some(version) = orca_tag
                && !emitted_orca
            {
                out.push_str(&format!(
                    " <metadata name=\"OrcaSlicer\">{version}</metadata>\n"
                ));
                emitted_orca = true;
            }
        } else {
            out.push_str(line);
        }
    }
    out
}

fn patch_archive(
    base: &[u8],
    application: &str,
    orca_tag: Option<&str>,
    empty_settings: bool,
) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let compression = member.compression();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(data).unwrap();
            data = patch_model_versions(&text, application, orca_tag).into_bytes();
        } else if name == "Metadata/project_settings.config" && empty_settings {
            data = b"{}\n".to_vec();
        }
        let options = zip::write::SimpleFileOptions::default().compression_method(compression);
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn has_plate_png(contents: &[(String, String)]) -> bool {
    contents.iter().any(|(key, _)| {
        key.ends_with(".png")
            && (key.contains("!Metadata/plate_")
                || key.contains("!Metadata/top_")
                || key.contains("!Metadata/pick_"))
    })
}

fn has_aux_thumb(contents: &[(String, String)], name: &str) -> bool {
    let needle = format!("!Auxiliaries/.thumbnails/{name}");
    contents.iter().any(|(key, _)| key.ends_with(&needle))
}

#[test]
fn old_plate_grid_thumbnails_dropped_without_aux_matches_native() {
    let cases = vec![
        (
            "old_bbs_140213",
            patch_archive(BOTH_PLATES_IMAGES, "BambuStudio-01.04.02.13", None, false),
        ),
        (
            "old_orca_159_beta",
            patch_archive(
                BOTH_PLATES_IMAGES,
                "BambuStudio-02.08.01.55",
                Some("1.5.9-beta"),
                false,
            ),
        ),
        (
            "new_orca_159",
            patch_archive(
                BOTH_PLATES_IMAGES,
                "BambuStudio-02.08.01.55",
                Some("1.5.9"),
                false,
            ),
        ),
        (
            "old_empty_cfg",
            patch_archive(BOTH_PLATES_IMAGES, "BambuStudio-01.04.02.13", None, true),
        ),
    ];
    let rows = vec![
        (
            "old_bbs_140213",
            "unsliced_export",
            args(&["--export-3mf", "o.3mf", "--outputdir", "out"]),
        ),
        (
            "old_bbs_140213",
            "slice_0_export",
            args(&["--slice", "0", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "old_bbs_140213",
            "slice_1_export",
            args(&["--slice", "1", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "old_bbs_140213",
            "slice_2_export",
            args(&["--slice", "2", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "old_orca_159_beta",
            "unsliced_export",
            args(&["--export-3mf", "o.3mf", "--outputdir", "out"]),
        ),
        (
            "old_orca_159_beta",
            "slice_1_export",
            args(&["--slice", "1", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "new_orca_159",
            "unsliced_export",
            args(&["--export-3mf", "o.3mf", "--outputdir", "out"]),
        ),
        (
            "new_orca_159",
            "slice_2_export",
            args(&["--slice", "2", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "old_empty_cfg",
            "unsliced_export",
            args(&["--export-3mf", "o.3mf", "--outputdir", "out"]),
        ),
    ];
    let results = run_matrix("old-grid-thumbs-noaux-", cases, &[], &rows);
    if results.is_empty() {
        return;
    }
    for (fixture, route, obs) in &results {
        assert_eq!(obs.rc, Some(0), "{fixture} {route}");
        if fixture == "old_bbs_140213" || fixture == "old_orca_159_beta" {
            assert!(!has_plate_png(&obs.contents), "{fixture} {route}");
        } else {
            assert!(has_plate_png(&obs.contents), "{fixture} {route}");
        }
    }
}

#[test]
fn old_plate_grid_thumbnails_keep_aux_covers_matches_native() {
    let cases = vec![(
        "old_aux_bbs_150008",
        patch_archive(COVER_FILES, "BambuStudio-01.05.00.08", None, false),
    )];
    let rows = vec![
        (
            "old_aux_bbs_150008",
            "unsliced_export",
            args(&["--export-3mf", "o.3mf", "--outputdir", "out"]),
        ),
        (
            "old_aux_bbs_150008",
            "slice_0_export",
            args(&["--slice", "0", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "old_aux_bbs_150008",
            "slice_1_export",
            args(&["--slice", "1", "--export-3mf", "out/o.3mf"]),
        ),
        (
            "old_aux_bbs_150008",
            "slice_2_export",
            args(&["--slice", "2", "--export-3mf", "out/o.3mf"]),
        ),
    ];
    let results = run_matrix("old-grid-thumbs-aux-", cases, &[], &rows);
    if results.is_empty() {
        return;
    }
    for (fixture, route, obs) in &results {
        assert_eq!(obs.rc, Some(0), "{fixture} {route}");
        assert!(!has_plate_png(&obs.contents), "{fixture} {route}");
        assert!(
            has_aux_thumb(&obs.contents, "thumbnail_3mf.png"),
            "{fixture} {route}"
        );
    }
}

#[test]
fn old_plate_grid_single_plate_thumbnails_dropped_matches_native() {
    let cases = vec![(
        "old_single_plate",
        patch_archive(SINGLE_PLATE, "BambuStudio-01.04.02.13", None, false),
    )];
    let rows = vec![
        (
            "old_single_plate",
            "unsliced_export",
            args(&["--export-3mf", "o.3mf", "--outputdir", "out"]),
        ),
        (
            "old_single_plate",
            "slice_1_export",
            args(&["--slice", "1", "--export-3mf", "out/o.3mf"]),
        ),
    ];
    let results = run_matrix("old-grid-thumbs-single-", cases, &[], &rows);
    if results.is_empty() {
        return;
    }
    for (fixture, route, obs) in &results {
        assert_eq!(obs.rc, Some(0), "{fixture} {route}");
        assert!(!has_plate_png(&obs.contents), "{fixture} {route}");
    }
}
