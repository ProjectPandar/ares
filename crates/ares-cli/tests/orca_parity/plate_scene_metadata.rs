use std::{fs, io::Cursor, io::Read, io::Write, path::Path, process::Command};

use ares_core::{ConfigOverrides, PlaterSession};
use quick_xml::escape::escape;
use serde::Deserialize;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, runner::stages};

const FIXTURE: &[u8] = include_bytes!("../../../../tests/parity/seam-paint-spiral/k1-plain.3mf");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const NAME: &str = "Plate A & B <C> \"D\"";
const KEYS: [&str; 3] = ["locked", "plater_name", "print_sequence"];

type PlateFields<'a> = [Option<&'a str>; 3];

#[test]
fn reads_and_saves_a_whitespace_padded_plate_lock() {
    compare_round_trip(
        [Some("true "), Some(NAME), None],
        [Some("true"), Some(NAME), None],
    );
}

#[test]
fn canonicalizes_a_numeric_plate_lock_as_unlocked() {
    compare_round_trip(
        [Some("1"), Some(NAME), None],
        [Some("false"), Some(NAME), None],
    );
}

#[test]
fn decodes_an_extra_layer_of_entities_in_a_loaded_plate_name() {
    compare_round_trip(
        [Some("false"), Some("Plate &lt;A&gt; &amp; B"), None],
        [Some("false"), Some("Plate <A> & B"), None],
    );
}

#[test]
fn saves_the_default_plate_print_sequence_as_by_layer() {
    compare_round_trip(
        [Some("false"), Some(NAME), Some("by default")],
        [Some("false"), Some(NAME), Some("by layer")],
    );
}

#[test]
fn preserves_a_canonical_locked_plate_and_escaped_name() {
    let fields = [Some("true"), Some(NAME), None];
    compare_round_trip(fields, fields);
}

#[test]
fn preserves_a_canonical_unlocked_plate_and_print_sequence() {
    let fields = [Some("false"), Some(NAME), Some("by layer")];
    compare_round_trip(fields, fields);
}

fn compare_round_trip(fields: PlateFields<'_>, expected: PlateFields<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("loaded plate metadata requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let input = fixture_with_plate_fields(fields);
    assert_eq!(
        plate_fields(&input),
        fields.map(|value| value.map(str::to_owned))
    );
    fs::write(work.join("input.3mf"), &input).unwrap();
    let native = native_save(&runner, "input.3mf", "native.3mf");
    let native_resaved = native_save(&runner, "native.3mf", "native-resaved.3mf");
    let (locked, ares) = ares_save(input, &work.join("ares.3mf"));
    let (reopened_locked, ares_resaved) = ares_save(ares.clone(), &work.join("ares-resaved.3mf"));

    if let Some(sequence) = expected[2] {
        check_reopened_sequence(&runner, sequence);
    }
    let expected_lock = expected[0] == Some("true");
    let expected = expected.map(|value| value.map(str::to_owned));
    assert_eq!(plate_fields(&native), expected, "Native save in {work:?}");
    assert_eq!(
        plate_fields(&native_resaved),
        expected,
        "Native resave in {work:?}"
    );
    assert_eq!(
        (
            locked,
            plate_fields(&ares),
            reopened_locked,
            plate_fields(&ares_resaved)
        ),
        (expected_lock, expected.clone(), expected_lock, expected),
        "Ares load, save, reopen and resave in {work:?}"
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

fn ares_save(input: Vec<u8>, path: &Path) -> (bool, Vec<u8>) {
    let session = PlaterSession::load(input).unwrap();
    let locked = session.is_plate_locked(0).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(path, &saved).unwrap();
    (locked, saved)
}

fn check_reopened_sequence(runner: &OrcaRunner, expected: &str) {
    let work = runner.work_dir();
    fs::create_dir(work.join("native-reopened")).unwrap();
    fs::create_dir(work.join("ares-reopened")).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice",
            "0",
            "--outputdir",
            "native-reopened",
            "native.3mf",
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap();
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(work)
        .args(["--slice", "0", "--outputdir", "ares-reopened", "ares.3mf"])
        .output()
        .unwrap();
    fs::write(work.join("ares-reopened/stderr"), &ares.stderr).unwrap();
    assert!(ares.status.success(), "{work:?}: {ares:?}");
    for directory in ["native-reopened", "ares-reopened"] {
        let gcode = fs::read_to_string(work.join(directory).join("plate_1.gcode")).unwrap();
        let actual: Vec<_> = gcode
            .lines()
            .filter_map(|line| line.strip_prefix("; print_sequence = "))
            .collect();
        assert_eq!(actual, [expected], "{work:?}/{directory}");
    }
}

#[derive(Deserialize)]
struct ModelSettings {
    #[serde(rename = "plate")]
    plates: Vec<Plate>,
}

#[derive(Deserialize)]
struct Plate {
    metadata: Vec<Metadata>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "@key")]
    key: String,
    #[serde(rename = "@value")]
    value: String,
}

fn plate_fields(input: &[u8]) -> [Option<String>; 3] {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut xml = String::new();
    archive
        .by_name(MODEL_SETTINGS)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let model: ModelSettings = quick_xml::de::from_str(&xml).unwrap();
    let [plate] = model.plates.as_slice() else {
        panic!("expected exactly one plate");
    };
    KEYS.map(|key| {
        let mut values = plate.metadata.iter().filter(|entry| entry.key == key);
        let value = values.next().map(|entry| entry.value.clone());
        assert!(values.next().is_none(), "duplicate plate key {key}");
        value
    })
}

fn fixture_with_plate_fields(fields: PlateFields<'_>) -> Vec<u8> {
    const ORIGINAL: &str =
        "<metadata key=\"plater_name\" value=\"\" /><metadata key=\"locked\" value=\"false\" />";
    let metadata: String = KEYS
        .into_iter()
        .zip(fields)
        .filter_map(|(key, value)| {
            value.map(|value| format!("<metadata key=\"{key}\" value=\"{}\" />", escape(value)))
        })
        .collect();
    let mut archive = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        if member.name() != MODEL_SETTINGS {
            writer.raw_copy_file(member).unwrap();
            continue;
        }
        let mut xml = String::new();
        member.read_to_string(&mut xml).unwrap();
        assert_eq!(xml.matches(ORIGINAL).count(), 1);
        writer
            .start_file(MODEL_SETTINGS, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(xml.replace(ORIGINAL, &metadata).as_bytes())
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}
