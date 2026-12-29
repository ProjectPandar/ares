use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{OrcaRunner, native_api_cli::NativeCase};

const PROJECT: &[u8] = include_bytes!("../../../../../tests/parity/per-object-skirt/disjoint.3mf");
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

fn with_object_angle(object_id: u32) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let anchor = format!("<object id=\"{object_id}\">");
    let replacement = format!("{anchor}\n    <metadata key=\"skirt_start_angle\" value=\"45\"/>");
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() == MODEL_SETTINGS {
            let mut settings = String::new();
            member.read_to_string(&mut settings).unwrap();
            assert_eq!(settings.matches(&anchor).count(), 1);
            output
                .start_file(MODEL_SETTINGS, SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(settings.replacen(&anchor, &replacement, 1).as_bytes())
                .unwrap();
        } else {
            output.raw_copy_file(member).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn compare(project: &[u8], prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, prefix);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn separate_skirts_with_default_angles_match_native() {
    compare(PROJECT, "skirt-start-angle-default-");
}

#[test]
fn non_first_object_starts_its_skirt_at_its_override_angle() {
    compare(&with_object_angle(3), "skirt-start-angle-non-first-");
}

#[test]
fn emitting_object_uses_its_angle_without_changing_the_other_skirt() {
    compare(&with_object_angle(2), "skirt-start-angle-emitter-");
}

fn with_plate_angle(value: &str) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        if member.name() == MODEL_SETTINGS {
            let mut settings = String::new();
            member.read_to_string(&mut settings).unwrap();
            let anchor = "<plate>";
            assert_eq!(settings.matches(anchor).count(), 1);
            let replacement =
                format!("{anchor}\n    <metadata key=\"skirt_start_angle\" value=\"{value}\"/>");
            output
                .start_file(MODEL_SETTINGS, SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(settings.replacen(anchor, &replacement, 1).as_bytes())
                .unwrap();
        } else {
            output.raw_copy_file(member).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn plate_skirt_start_angle_decimal_words_match_native() {
    for (label, value) in [
        ("plus", "+12.5"),
        ("blank", " 12.5"),
        ("trailing-blank", "12.5 "),
        ("suffix", "12.5abc"),
        ("min", "-180"),
        ("max", "180"),
        ("over-max", "180.0001"),
        ("empty", ""),
    ] {
        compare(
            &with_plate_angle(value),
            &format!("plate-skirt-start-angle-{label}-"),
        );
    }
}
