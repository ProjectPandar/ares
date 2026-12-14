use std::io::{Cursor, Read, Write};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::compare_saved_project_files;

const CROSSING_GAPS: &[u8] =
    include_bytes!("../../../../../../tests/parity/mesh-edge-pairing/crossing-gaps.3mf");
const BRIM_EARS: &[u8] =
    include_bytes!("../../../../../../tests/parity/per-object-skirt-brim-types/brim-ears.3mf");
const REVERSED_BUILD: &[u8] =
    include_bytes!("../../../../../../tests/parity/shared-mesh-centering/reversed-build.3mf");
const THREE_OBJECTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf"
);
const FOUR_OBJECTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_four_pla.3mf"
);
const THIRTEEN_OBJECTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_h2c_thirteen_defined_xy.3mf"
);

#[test]
fn cli_export_stl_saved_project_two_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-crossing",
        CROSSING_GAPS,
        false,
        &["obj_1_cube10.stl", "obj_2_other-cube.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_two_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-crossing",
        CROSSING_GAPS,
        true,
        &["obj_1_cube10.stl", "obj_2_other-cube.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_two_objects_same_name_matches_native() {
    compare_saved_project_files(
        "saved-multi-same-name",
        BRIM_EARS,
        false,
        &["obj_1_overhang.stl", "obj_2_overhang.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_two_objects_same_name_matches_native() {
    compare_saved_project_files(
        "saved-multi-same-name",
        BRIM_EARS,
        true,
        &["obj_1_overhang.stl", "obj_2_overhang.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_reversed_build_order_matches_native() {
    compare_saved_project_files(
        "saved-multi-reversed-build",
        REVERSED_BUILD,
        false,
        &["obj_1_object-3.stl", "obj_2_object-2.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_reversed_build_order_matches_native() {
    compare_saved_project_files(
        "saved-multi-reversed-build",
        REVERSED_BUILD,
        true,
        &["obj_1_object-3.stl", "obj_2_object-2.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_three_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-three",
        THREE_OBJECTS,
        false,
        &["obj_1_cube-1.stl", "obj_2_cube-2.stl", "obj_3_cube-3.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_three_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-three",
        THREE_OBJECTS,
        true,
        &["obj_1_cube-1.stl", "obj_2_cube-2.stl", "obj_3_cube-3.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_four_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-four",
        FOUR_OBJECTS,
        false,
        &[
            "obj_1_cube-1.stl",
            "obj_2_cube-2.stl",
            "obj_3_cube-3.stl",
            "obj_4_cube-4.stl",
        ],
    );
}

#[test]
fn cli_export_stls_saved_project_four_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-four",
        FOUR_OBJECTS,
        true,
        &[
            "obj_1_cube-1.stl",
            "obj_2_cube-2.stl",
            "obj_3_cube-3.stl",
            "obj_4_cube-4.stl",
        ],
    );
}

#[test]
fn cli_export_stl_saved_project_thirteen_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-thirteen",
        THIRTEEN_OBJECTS,
        false,
        &[
            "obj_1_cube-1.stl",
            "obj_2_cube-2.stl",
            "obj_3_cube-3.stl",
            "obj_4_cube-4.stl",
            "obj_5_cube-5.stl",
            "obj_6_cube-6.stl",
            "obj_7_cube-7.stl",
            "obj_8_cube-8.stl",
            "obj_9_cube-9.stl",
            "obj_10_cube-10.stl",
            "obj_11_cube-11.stl",
            "obj_12_cube-12.stl",
            "obj_13_cube-13.stl",
        ],
    );
}

#[test]
fn cli_export_stls_saved_project_thirteen_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-thirteen",
        THIRTEEN_OBJECTS,
        true,
        &[
            "obj_1_cube-1.stl",
            "obj_2_cube-2.stl",
            "obj_3_cube-3.stl",
            "obj_4_cube-4.stl",
            "obj_5_cube-5.stl",
            "obj_6_cube-6.stl",
            "obj_7_cube-7.stl",
            "obj_8_cube-8.stl",
            "obj_9_cube-9.stl",
            "obj_10_cube-10.stl",
            "obj_11_cube-11.stl",
            "obj_12_cube-12.stl",
            "obj_13_cube-13.stl",
        ],
    );
}

#[test]
fn cli_export_stl_saved_project_second_object_name_fallback_matches_native() {
    compare_saved_project_files(
        "saved-multi-second-fallback",
        &without_second_object_entry(CROSSING_GAPS),
        false,
        &["obj_1_cube10.stl", "obj_2_Object_2.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_second_object_name_fallback_matches_native() {
    compare_saved_project_files(
        "saved-multi-second-fallback",
        &without_second_object_entry(CROSSING_GAPS),
        true,
        &["obj_1_cube10.stl", "obj_2_Object_2.stl"],
    );
}

/// The same saved project with the second object's entry (id 3) dropped
/// from `Metadata/model_settings.config`, built in memory from the
/// committed corpus input so no derived archive is committed.
fn without_second_object_entry(input: &[u8]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/model_settings.config" {
            let mut text = String::from_utf8(bytes).unwrap();
            let start = text.find("<object id=\"3\">").unwrap();
            let end = text[start..].find("</object>").unwrap() + start + "</object>".len();
            text.replace_range(start..end, "");
            bytes = text.into_bytes();
        }
        zip.start_file(&name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
