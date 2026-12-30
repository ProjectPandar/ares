use std::io::Read;

use super::support::{Runner, compare, replace_members};

const SIMPLE: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn edit_settings(input: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
    let text = String::from_utf8(member(input, "Metadata/model_settings.config")).unwrap();
    replace_members(
        input,
        &[(
            "Metadata/model_settings.config",
            Some(edit(&text).into_bytes()),
        )],
    )
}

#[test]
fn model_settings_numeric_and_missing_attributes_match_native() {
    let Some(runner) = Runner::from_env("s4-settings") else {
        return;
    };
    for (label, edit) in [
        (
            "object-id-slash",
            edit_settings(SIMPLE, |text| {
                text.replacen("<object id=\"2\"", "<object id=\"a/b\"", 1)
            }),
        ),
        (
            "object-id-negative",
            edit_settings(SIMPLE, |text| {
                text.replacen("<object id=\"2\"", "<object id=\"-1\"", 1)
            }),
        ),
        (
            "object-id-spaces",
            edit_settings(SIMPLE, |text| {
                text.replacen("<object id=\"2\"", "<object id=\" 2 \"", 1)
            }),
        ),
        (
            "object-id-text",
            edit_settings(SIMPLE, |text| {
                text.replacen("<object id=\"2\"", "<object id=\"abc\"", 1)
            }),
        ),
        (
            "object-missing-id",
            edit_settings(SIMPLE, |text| {
                text.replacen("<object id=\"2\"", "<object", 1)
            }),
        ),
        (
            "metadata-missing-value",
            edit_settings(SIMPLE, |text| {
                text.replacen(
                    "<metadata key=\"name\" value=\"cube10.stl\"/>",
                    "<metadata key=\"name\"/>",
                    1,
                )
            }),
        ),
        (
            "part-id-negative",
            edit_settings(SIMPLE, |text| {
                text.replacen("<part id=\"1\"", "<part id=\"-1\"", 1)
            }),
        ),
        (
            "part-id-text",
            edit_settings(SIMPLE, |text| {
                text.replacen("<part id=\"1\"", "<part id=\"abc\"", 1)
            }),
        ),
    ] {
        let (native, _) = compare(
            &runner,
            label,
            ("saved.3mf", &edit),
            &["--export-3mf", "out.3mf"],
            |_| {},
        );
        assert_eq!(native.code, Some(0), "{label}");
    }
}

// bbs_3mf.cpp:539-543,4578-4612: a missing value is an empty value.
#[test]
fn object_options_without_a_value_match_native() {
    let Some(runner) = Runner::from_env("s4-option-value") else {
        return;
    };
    let extruder = "<metadata key=\"extruder\" value=\"1\"/>";
    for (key, code) in [
        ("extruder", 250),
        ("layer_height", 250),
        ("brim_type", 0),
        ("enable_support", 0),
        ("module", 0),
        ("unknown", 0),
    ] {
        let edit = edit_settings(SIMPLE, |text| {
            text.replacen(extruder, &format!("{extruder}<metadata key=\"{key}\"/>"), 1)
        });
        let args = ["--export-3mf", "out.3mf"];
        let (native, _) = compare(&runner, key, ("saved.3mf", &edit), &args, |_| {});
        assert_eq!(native.code, Some(code), "{key}");
    }
}

#[test]
fn empty_model_settings_fails_like_native() {
    let Some(runner) = Runner::from_env("s4-empty-settings") else {
        return;
    };
    for (label, bytes) in [
        ("empty-model-settings", Vec::new()),
        (
            "truncated-model-settings",
            member(SIMPLE, "Metadata/model_settings.config")[..48].to_vec(),
        ),
    ] {
        let damaged = replace_members(SIMPLE, &[("Metadata/model_settings.config", Some(bytes))]);
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &["--info"], |_| {});
        assert_eq!(native.code, Some(250), "{label}");
    }
}
