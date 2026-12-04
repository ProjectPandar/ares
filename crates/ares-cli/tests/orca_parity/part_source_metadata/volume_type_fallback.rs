use std::{fs, io::BufReader, io::Cursor, path::Path};

use quick_xml::de::from_reader;
use serde::Deserialize;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{FIXTURE, OrcaRunner, SETTINGS, nonfinite::motion_commands, sliced_cli::sliced_export};

const NORMAL: &str = "normal_part";
const MODIFIER: &str = "modifier_part";
const UNKNOWN: &str = "unrecognized_type";

#[test]
fn missing_subtype_saves_as_normal_part() {
    compare(None, None);
}

#[test]
fn empty_subtype_saves_as_normal_part() {
    compare(Some(""), None);
}

#[test]
fn unknown_subtype_saves_as_normal_part() {
    compare(Some(UNKNOWN), None);
}

#[test]
fn unknown_legacy_part_type_resets_modifier_to_normal_part() {
    compare(Some(MODIFIER), Some(("part_type", UNKNOWN)));
}

#[test]
fn unknown_legacy_volume_type_resets_modifier_to_normal_part() {
    compare(Some(MODIFIER), Some(("volume_type", UNKNOWN)));
}

#[test]
fn known_legacy_override_after_unknown_subtype_saves_as_normal_part() {
    compare(Some(UNKNOWN), Some(("volume_type", NORMAL)));
}

#[test]
fn explicit_normal_part_is_preserved() {
    compare(Some(NORMAL), None);
}

#[test]
fn known_legacy_part_type_overrides_modifier() {
    compare(Some(MODIFIER), Some(("part_type", NORMAL)));
}

#[test]
fn known_legacy_volume_type_overrides_modifier() {
    compare(Some(MODIFIER), Some(("volume_type", NORMAL)));
}

fn compare(subtype: Option<&str>, legacy: Option<(&str, &str)>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "loaded volume type fallback requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir();
    let input = rewrite_project(FIXTURE, |name, xml| {
        const ORIGINAL: &str = r#"<part id="11" subtype="normal_part">"#;
        if name != SETTINGS {
            return xml.to_owned();
        }
        assert_eq!(xml.matches(ORIGINAL).count(), 1);
        let attrs = subtype.map_or_else(String::new, |s| format!(r#" subtype="{s}""#));
        let metadata = legacy.map_or_else(String::new, |(key, value)| {
            format!(r#"<metadata key="{key}" value="{value}" />"#)
        });
        xml.replacen(ORIGINAL, &format!(r#"<part id="11"{attrs}>{metadata}"#), 1)
    });
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(saved_subtype(&native), NORMAL, "Native subtype in {work:?}");
    let expected_motion = motion_commands(&native);
    assert_eq!(expected_motion.len(), 695, "Native motion in {work:?}");

    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    assert_eq!(saved_subtype(&ares), NORMAL, "Ares subtype in {work:?}");
    assert_eq!(
        motion_commands(&ares),
        expected_motion,
        "Ares motion in {work:?}"
    );
}

fn saved_subtype(bytes: &[u8]) -> String {
    #[derive(Deserialize)]
    struct Settings {
        object: Object,
    }

    #[derive(Deserialize)]
    struct Object {
        part: Part,
    }

    #[derive(Deserialize)]
    struct Part {
        #[serde(rename = "@subtype")]
        subtype: String,
        metadata: Vec<Metadata>,
    }

    #[derive(Deserialize)]
    struct Metadata {
        #[serde(rename = "@key")]
        key: String,
    }

    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let settings: Settings =
        from_reader(BufReader::new(archive.by_name(SETTINGS).unwrap())).unwrap();
    let part = settings.object.part;
    assert!(
        part.metadata
            .iter()
            .all(|m| !matches!(m.key.as_str(), "part_type" | "volume_type"))
    );
    part.subtype
}
