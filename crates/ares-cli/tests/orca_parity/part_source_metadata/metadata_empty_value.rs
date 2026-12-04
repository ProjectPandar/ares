use std::{fs, io::BufReader, io::Cursor, path::Path};

use quick_xml::de::from_reader;
use serde::Deserialize;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{FIXTURE, OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export};

const MODULE: &str = r#"<metadata key="module" value="DraftModule" />"#;
const PART_NAME: &str = r#"<metadata key="name" value="Part 1" />"#;
const UNVALUED_MODULE: &str = r#"<metadata key="module" />"#;
const EMPTY_MODULE: &str = r#"<metadata key="module" value="" />"#;
const UNVALUED_NAME: &str = r#"<metadata key="name" />"#;
const EMPTY_NAME: &str = r#"<metadata key="name" value="" />"#;

#[test]
fn missing_module_value_clears_the_prior_object_module() {
    compare(|xml| with_final_module(xml, UNVALUED_MODULE), "Part 1");
}

#[test]
fn missing_part_name_value_inherits_the_object_name() {
    compare(|xml| with_part_name(xml, UNVALUED_NAME), "Probe");
}

#[test]
fn final_missing_part_name_value_clears_the_prior_name() {
    compare(|xml| with_final_part_name(xml, UNVALUED_NAME), "Probe");
}

#[test]
fn explicit_empty_module_value_clears_the_prior_object_module() {
    compare(|xml| with_final_module(xml, EMPTY_MODULE), "Part 1");
}

#[test]
fn explicit_empty_part_name_value_inherits_the_object_name() {
    compare(|xml| with_part_name(xml, EMPTY_NAME), "Probe");
}

#[test]
fn final_explicit_empty_part_name_value_clears_the_prior_name() {
    compare(|xml| with_final_part_name(xml, EMPTY_NAME), "Probe");
}

#[test]
fn unchanged_project_preserves_the_explicit_part_name() {
    compare(str::to_owned, "Part 1");
}

fn with_final_module(xml: &str, record: &str) -> String {
    const END: &str = "</object>";
    assert_eq!(xml.matches(END).count(), 1);
    xml.replacen(END, &format!("{MODULE}{record}{END}"), 1)
}

fn with_part_name(xml: &str, record: &str) -> String {
    assert_eq!(xml.matches(PART_NAME).count(), 1);
    xml.replacen(PART_NAME, record, 1)
}

fn with_final_part_name(xml: &str, record: &str) -> String {
    const END: &str = "</part>";
    assert_eq!(xml.matches(END).count(), 1);
    assert_eq!(xml.matches(PART_NAME).count(), 1);
    xml.replacen(END, &format!("{record}{END}"), 1)
}

fn compare(patch_settings: impl Fn(&str) -> String, expected_part_name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("loaded metadata values require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let input = rewrite_project(FIXTURE, |name, xml| {
        if name == SETTINGS {
            patch_settings(xml)
        } else {
            xml.to_owned()
        }
    });
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_names(&native, expected_part_name);
    let expected_motion = motion_commands(&native);
    assert_eq!(expected_motion.len(), 695, "Native motion in {work:?}");

    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    assert_names(&ares, expected_part_name);
    assert_eq!(
        motion_commands(&ares),
        expected_motion,
        "Ares motion in {work:?}"
    );
}

fn assert_names(bytes: &[u8], expected_part_name: &str) {
    #[derive(Deserialize)]
    struct Settings {
        object: Object,
    }

    #[derive(Deserialize)]
    struct Object {
        metadata: Vec<Metadata>,
        part: Part,
    }

    #[derive(Deserialize)]
    struct Part {
        metadata: Vec<Metadata>,
    }

    #[derive(Deserialize)]
    struct Metadata {
        #[serde(rename = "@key")]
        key: Option<String>,
        #[serde(rename = "@value")]
        value: Option<String>,
    }

    fn name(metadata: &[Metadata]) -> &str {
        let entries: Vec<_> = metadata
            .iter()
            .filter(|entry| entry.key.as_deref() == Some("name"))
            .collect();
        let [entry] = entries.as_slice() else {
            panic!("expected exactly one saved name");
        };
        entry.value.as_deref().unwrap()
    }

    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let settings: Settings =
        from_reader(BufReader::new(archive.by_name(SETTINGS).unwrap())).unwrap();
    let object = settings.object;
    assert_eq!(name(&object.metadata), "Probe");
    assert!(
        object
            .metadata
            .iter()
            .all(|entry| entry.key.as_deref() != Some("module"))
    );
    assert_eq!(name(&object.part.metadata), expected_part_name);
}
