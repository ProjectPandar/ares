//! `default_junction_deviation` is object-scoped (`GCode.cpp:6653,6868-6869`):
//! first-layer `M205 J` follows the first object of the layer and each
//! sequential object's own `PrintObjectConfig`.

use super::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive};

const BELOW_LIMIT: &[u8] =
    include_bytes!("../../../../../tests/parity/junction-deviation/below-limit.3mf");
const BY_OBJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/junction-deviation/by-object.3mf");

fn insert_metadata(xml: &str, marker: &str, key: &str, value: &str) -> String {
    let start = xml.find(marker).unwrap();
    let end = xml[start..].find('>').unwrap() + start + 1;
    format!(
        "{}<metadata key=\"{key}\" value=\"{value}\"/>{}",
        &xml[..end],
        &xml[end..]
    )
}

fn object_override(project: &[u8], oid: &str, key: &str, value: &str) -> Vec<u8> {
    let marker = format!("<object id=\"{oid}\"");
    rewrite_archive(project, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| insert_metadata(text, &marker, key, value))
    })
}

fn compare(label: &str, project: &[u8]) -> String {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let case = NativeCase::slice(&runner, project, label);
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 24, 0, 0, 0,
    ));
    case.native
}

#[test]
fn junction_deviation_first_object_override() {
    let project = object_override(BELOW_LIMIT, "2", "default_junction_deviation", "0.02");
    let native = compare("jd-object-first-", &project);
    assert!(native.contains("M205 J0.020"));
}

#[test]
fn junction_deviation_first_object_clamps_to_machine_limit() {
    let project = object_override(BELOW_LIMIT, "2", "default_junction_deviation", "0.2");
    let native = compare("jd-object-clamp-", &project);
    assert_eq!(native.lines().filter(|l| *l == "M205 J0.080").count(), 2);
}

#[test]
fn junction_deviation_second_object_ignored_on_shared_layer() {
    let project = object_override(BELOW_LIMIT, "4", "default_junction_deviation", "0.03");
    let native = compare("jd-object-second-", &project);
    assert!(native.contains("M205 J0.005") && !native.contains("M205 J0.030"));
}

#[test]
fn junction_deviation_by_object_uses_each_object_config() {
    let project = object_override(BY_OBJECT, "2", "default_junction_deviation", "0.02");
    let project = object_override(&project, "3", "default_junction_deviation", "0.03");
    let native = compare("jd-object-by-object-", &project);
    assert!(native.contains("M205 J0.020") && native.contains("M205 J0.030"));
}
