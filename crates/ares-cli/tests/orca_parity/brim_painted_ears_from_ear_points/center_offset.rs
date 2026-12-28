//! Painted brim ear `PrintObject::center_offset()` parity (`Brim.cpp:412-415`)
//! on multi-volume and differently-rotated multi-instance 3MFs.

use std::fs;
use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, stages};

const MULTIPART_ROTATED_DUPLICATE: &[u8] = include_bytes!(
    "../../../../../tests/parity/saved-multipart-affine-instances/rotated-duplicate.3mf"
);
const MULTIPART_ROTATED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-multipart-affine-instances/rotated.3mf");
const ROTATED_PAINTED: &[u8] =
    include_bytes!("../../../../../tests/parity/painted-brim-rotated-instance/rotated-painted.3mf");

fn mutate_archive(
    base: &[u8],
    settings_patch: &[(&str, &str)],
    brim_points: &str,
    model_xml_patch: impl Fn(String) -> String,
) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(&mut out);
    let options = SimpleFileOptions::default();
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/brim_ear_points.txt" {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            let map = config.as_object_mut().unwrap();
            for (key, value) in settings_patch {
                map.insert((*key).to_owned(), Value::String((*value).to_owned()));
            }
            bytes = serde_json::to_vec_pretty(&config).unwrap();
        } else if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = model_xml_patch(text).into_bytes();
        }
        writer.start_file(&name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file("Metadata/brim_ear_points.txt", options)
        .unwrap();
    writer.write_all(brim_points.as_bytes()).unwrap();
    writer.finish().unwrap();
    out.into_inner()
}

fn assert_painted_parity(label: &str, input: &[u8], require_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = crate::artifacts::root_from_env().unwrap();
    let directory = tempfile::Builder::new()
        .prefix(&format!("{label}-"))
        .tempdir_in(&root)
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    let output = directory.join("orca");
    fs::write(&path, input).unwrap();
    fs::create_dir(&output).unwrap();
    let args = [
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        output.to_str().unwrap().to_owned(),
        path.to_str().unwrap().to_owned(),
    ];
    stages::run(
        runner.bin(),
        args.iter().cloned(),
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let reference = fs::read(output.join("plate_1.gcode")).unwrap();
    if require_brim {
        assert!(
            std::str::from_utf8(&reference)
                .unwrap()
                .contains(";TYPE:Brim\n"),
            "Native brim activation for {label}"
        );
    }
    let outcome = crate::artifacts::compare(
        &root,
        label,
        Ok(input),
        Ok(&reference),
        json!({
            "kind": "brim_painted_center_offset_native",
            "native_command_directory": directory,
            "source": "Brim.cpp:412-415",
        }),
    )
    .unwrap();
    assert_eq!(
        outcome.status, "PASS",
        "{}; {:?}",
        outcome.detail, outcome.artifacts
    );
}

#[test]
fn multivol_saved_rotated_duplicate_painted_brim_matches_native() {
    let input = mutate_archive(
        MULTIPART_ROTATED_DUPLICATE,
        &[("brim_type", "painted"), ("brim_width", "4")],
        "brim_points_format_version=0\nobject_id=1|-5 -5 -10 5 10 5 -10 5\n",
        |xml| xml,
    );
    assert_painted_parity("brim-painted-mv-rot-dup", &input, true);
}

#[test]
fn multivol_saved_rotated_painted_brim_matches_native() {
    let input = mutate_archive(
        MULTIPART_ROTATED,
        &[("brim_type", "painted"), ("brim_width", "4")],
        "brim_points_format_version=0\nobject_id=1|-5 -5 -10 5 10 5 -10 5\n",
        |xml| xml,
    );
    assert_painted_parity("brim-painted-mv-rot", &input, false);
}

#[test]
fn multivol_offset_efc_and_diff_rot_instances_painted_brim_matches_native() {
    let input = mutate_archive(
        ROTATED_PAINTED,
        &[
            ("brim_type", "painted"),
            ("brim_width", "4"),
            ("brim_use_efc_outline", "1"),
            ("elefant_foot_compensation", "0.2"),
        ],
        "brim_points_format_version=0\nobject_id=1|-5 -5 -5 5 25 15 -5 5\n",
        |xml| {
            let comp2 = concat!(
                "    <component p:path=\"/3D/Objects/cube10.stl_1.model\" objectid=\"1\" ",
                "p:UUID=\"00010000-b206-40ff-9872-83e8017abed2\" ",
                "transform=\"1 0 0 0 1 0 0 0 1 20 10 0\"/>\n   </components>",
            );
            let item2 = concat!(
                "  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb5\" ",
                "transform=\"0 1 0 -1 0 0 0 0 1 150 110 5\" printable=\"1\" auto_drop=\"1\"/>\n </build>",
            );
            xml.replace("   </components>", comp2)
                .replace(
                    "transform=\"1 0 0 0 0 1 0 -1 0 110 110 5\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 70 110 5\"",
                )
                .replace(" </build>", item2)
        },
    );
    assert_painted_parity("brim-painted-mv-efc-diff-rot", &input, true);
}
