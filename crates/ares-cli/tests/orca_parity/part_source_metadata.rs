use std::{fs, io::Cursor, io::Read, io::Write, path::Path};

use ares_core::{ConfigOverrides, PlaterSession};
use quick_xml::escape::escape;
use serde::Deserialize;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, runner::stages};

#[path = "part_source_metadata/four_part_offsets.rs"]
mod four_part_offsets;
#[path = "part_source_metadata/implicit_offsets.rs"]
mod implicit_offsets;
#[path = "part_source_metadata/mesh_stat_records.rs"]
mod mesh_stat_records;
#[path = "part_source_metadata/multipart_fallback.rs"]
mod multipart_fallback;
#[path = "part_source_metadata/multipart_offsets.rs"]
mod multipart_offsets;
#[path = "part_source_metadata/nonfinite.rs"]
mod nonfinite;
#[path = "part_source_metadata/shared_mesh_offsets.rs"]
mod shared_mesh_offsets;
#[path = "part_source_metadata/shared_mesh_resources.rs"]
mod shared_mesh_resources;
#[path = "part_source_metadata/sliced_cli.rs"]
mod sliced_cli;
#[path = "part_source_metadata/three_part_offsets.rs"]
mod three_part_offsets;
#[path = "part_source_metadata/unsliced_cli.rs"]
mod unsliced_cli;
#[path = "part_source_metadata/volume_metadata_order.rs"]
mod volume_metadata_order;
#[path = "part_source_metadata/volume_type_fallback.rs"]
mod volume_type_fallback;

const FIXTURE: &[u8] = include_bytes!("../../../../tests/parity/seam-paint-spiral/k1-plain.3mf");
const SETTINGS: &str = "Metadata/model_settings.config";
const FILE: &str = "Source A & B.stl";
const CANONICAL: Fields<'static> = &[
    ("source_file", FILE),
    ("source_object_id", "2"),
    ("source_volume_id", "3"),
    ("source_offset_x", "0.25"),
    ("source_offset_y", "-0.5"),
    ("source_offset_z", "0"),
];

type Fields<'a> = &'a [(&'a str, &'a str)];

#[test]
fn saves_the_last_loaded_part_source_values() {
    let last = [
        ("source_file", "private/Final.stl"),
        ("source_object_id", "7"),
        ("source_volume_id", "8"),
        ("source_offset_x", "0.75"),
    ];
    let expected = [
        ("source_file", "Final.stl"),
        ("source_object_id", "7"),
        ("source_volume_id", "8"),
        ("source_offset_x", "0.75"),
        ("source_offset_y", "-0.5"),
        ("source_offset_z", "0"),
    ];
    compare_round_trip(&[CANONICAL, &last].concat(), &expected);
}

#[test]
fn saves_an_explicit_source_after_an_empty_entry() {
    let mut input = vec![("source_file", "")];
    input.extend_from_slice(CANONICAL);
    compare_round_trip(&input, CANONICAL);
}

#[test]
fn omits_inactive_part_source_unit_flags() {
    let flags = [("source_in_inches", "0"), ("source_in_meters", "true")];
    compare_round_trip(&[CANONICAL, &flags].concat(), CANONICAL);
}

#[test]
fn omits_a_part_source_unit_flag_cleared_by_a_later_entry() {
    let flags = [("source_in_inches", "1"), ("source_in_inches", "0")];
    compare_round_trip(&[CANONICAL, &flags].concat(), CANONICAL);
}

#[test]
fn loads_and_saves_a_part_source_id_with_a_decimal_prefix() {
    compare_numeric_prefix("source_object_id", " +02suffix", CANONICAL);
}

#[test]
fn loads_and_saves_a_part_source_offset_with_a_decimal_prefix() {
    let mut expected = CANONICAL.to_vec();
    expected[3].1 = "-0.25";
    compare_numeric_prefix("source_offset_x", " -0.25mm", &expected);
}

#[test]
fn preserves_a_canonical_part_source_converted_from_inches() {
    compare_active_flag("source_in_inches");
}

#[test]
fn preserves_a_canonical_part_source_converted_from_meters() {
    compare_active_flag("source_in_meters");
}

fn compare_numeric_prefix(key: &str, wire: &str, expected: Fields<'_>) {
    let mut input = expected.to_vec();
    input.iter_mut().find(|entry| entry.0 == key).unwrap().1 = wire;
    compare_round_trip(&input, expected);
}

fn compare_active_flag(key: &str) {
    let mut input = [CANONICAL, &[(key, "1")]].concat();
    input[0].1 = "private/folder/Source A & B.stl";
    let expected = [CANONICAL, &[(key, "1")]].concat();
    compare_round_trip(&input, &expected);
}

fn compare_round_trip(fields: Fields<'_>, expected: Fields<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("part source metadata requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let input = fixture_with_source(fields);
    fs::write(work.join("input.3mf"), &input).unwrap();
    let mut expected: Vec<_> = expected
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    expected.sort_unstable();
    let native = native_save(&runner, "input.3mf", "native.3mf");
    let native_resaved = native_save(&runner, "native.3mf", "native-resaved.3mf");
    assert_eq!(source_fields(&native), expected, "Native save in {work:?}");
    assert_eq!(
        source_fields(&native_resaved),
        expected,
        "Native resave in {work:?}"
    );
    let ares = ares_save(input, &work.join("ares.3mf"));
    let ares_resaved = ares_save(ares.clone(), &work.join("ares-resaved.3mf"));
    assert_eq!(
        (source_fields(&ares), source_fields(&ares_resaved)),
        (expected.clone(), expected),
        "Ares save and resave in {work:?}"
    );
}

fn native_save(runner: &OrcaRunner, input: &str, output: &str) -> Vec<u8> {
    let work = runner.work_dir();
    stages::run(
        runner.bin(),
        ["--arrange", "0", "--export-3mf", output, input].map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();
    fs::read(work.join(output)).unwrap()
}

fn ares_save(input: Vec<u8>, path: &Path) -> Vec<u8> {
    let session =
        PlaterSession::load(input).unwrap_or_else(|err| panic!("Ares load before {path:?}: {err}"));
    let output = session.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(path, &output).unwrap();
    output
}

#[derive(Deserialize)]
struct ModelSettings {
    #[serde(rename = "object")]
    objects: Vec<Object>,
}

#[derive(Deserialize)]
struct Object {
    #[serde(rename = "part")]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    metadata: Vec<Metadata>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "@key")]
    key: String,
    #[serde(rename = "@value")]
    value: String,
}

fn source_fields(bytes: &[u8]) -> Vec<(String, String)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(SETTINGS)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let config: ModelSettings = quick_xml::de::from_str(&xml).unwrap();
    let [object] = config.objects.as_slice() else {
        panic!("expected one object");
    };
    let [part] = object.parts.as_slice() else {
        panic!("expected one part");
    };
    let mut fields: Vec<_> = part
        .metadata
        .iter()
        .filter(|entry| entry.key.starts_with("source_"))
        .map(|entry| (entry.key.clone(), entry.value.clone()))
        .collect();
    fields.sort_unstable();
    fields
}

fn fixture_with_source(fields: Fields<'_>) -> Vec<u8> {
    const PART_NAME: &str = "<metadata key=\"name\" value=\"Part 1\" />";
    let metadata: String = fields
        .iter()
        .map(|&(key, value)| format!("<metadata key=\"{key}\" value=\"{}\" />", escape(value)))
        .collect();
    let mut archive = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        if member.name() != SETTINGS {
            writer.raw_copy_file(member).unwrap();
            continue;
        }
        let mut xml = String::new();
        member.read_to_string(&mut xml).unwrap();
        assert_eq!(xml.matches(PART_NAME).count(), 1);
        writer
            .start_file(SETTINGS, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(
                xml.replace(PART_NAME, &format!("{PART_NAME}{metadata}"))
                    .as_bytes(),
            )
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}
