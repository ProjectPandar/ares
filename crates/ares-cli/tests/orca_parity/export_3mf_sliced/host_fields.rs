use std::{fs, path::Path};

use ares_core::{SlicerContext, export_saved_sliced_3mf};
use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{GCODE, invoke, read_members, write_saved_input};
use crate::OrcaRunner;

const SETTINGS_MEMBER: &str = "Metadata/project_settings.config";
const SOURCE: &str = "saved.3mf";
const OUTPUT: &str = "export.3mf";
const HOST_STRINGS: [(&str, &str); 7] = [
    ("print_host", "http://printer.invalid:7125"),
    ("print_host_webui", "http://printer.invalid/ui"),
    ("printhost_apikey", "fixture-token"),
    ("printhost_cafile", "/nonexistent/fixture-ca.pem"),
    ("printhost_user", "fixture-user"),
    ("printhost_password", "fixture-password"),
    ("printhost_port", "fixture-queue"),
];
const FLAGS: [&str; 2] = [
    "printhost_authorization_type",
    "printhost_ssl_ignore_revoke",
];

#[derive(Clone, Copy)]
enum Fields {
    Omitted,
    Empty,
    Configured,
    FlagsOnly,
}

impl Fields {
    fn host_string(self, fixture: &'static str) -> Option<&'static str> {
        match self {
            Self::Omitted | Self::FlagsOnly => None,
            Self::Empty => Some(""),
            Self::Configured => Some(fixture),
        }
    }

    fn flags(self) -> [&'static str; 2] {
        match self {
            Self::Omitted | Self::Empty => ["key", "0"],
            Self::Configured | Self::FlagsOnly => ["user", "1"],
        }
    }
}

#[test]
fn full_export_does_not_synthesize_host_strings() {
    compare_cli(false, Fields::Omitted);
}

#[test]
fn full_export_keeps_explicit_empty_host_strings() {
    compare_cli(false, Fields::Empty);
}

#[test]
fn full_export_keeps_configured_host_strings() {
    compare_cli(false, Fields::Configured);
}

#[test]
fn min_save_does_not_synthesize_host_strings() {
    compare_cli(true, Fields::Omitted);
}

#[test]
fn min_save_keeps_explicit_empty_host_strings() {
    compare_cli(true, Fields::Empty);
}

#[test]
fn min_save_keeps_configured_host_strings() {
    compare_cli(true, Fields::Configured);
}

#[tokio::test]
async fn secure_print_job_omits_configured_host_strings() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = saved_input(&runner, root);
    let mut settings = Vec::new();
    for (label, fields) in [
        ("flags-only", Fields::FlagsOnly),
        ("configured", Fields::Configured),
    ] {
        let path = root.join(label);
        fs::create_dir(&path).unwrap();
        let input = project_with_fields(&source, fields, &path);
        let output = export_saved_sliced_3mf(&input, SOURCE, true, SlicerContext::new(0))
            .await
            .unwrap();
        fs::write(path.join(OUTPUT), output).unwrap();
        let raw = output_settings(&path, true);
        assert_fields(&raw, Fields::FlagsOnly, true);
        settings.push(raw);
    }
    assert!(
        settings[0] == settings[1],
        "secure settings changed: {}",
        root.display()
    );
}

fn compare_cli(min_save: bool, fields: Fields) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = saved_input(&runner, root);
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for path in [&native, &ares] {
        fs::create_dir_all(path.join("out")).unwrap();
    }
    let input = project_with_fields(&source, fields, &native);
    let mut args = vec!["--slice", "1", "--export-3mf", OUTPUT, SOURCE];
    if min_save {
        args.insert(0, "--min-save");
    }
    assert_eq!(
        invoke(runner.bin(), &native, &args),
        Some(0),
        "{}",
        native.display()
    );
    let expected = output_settings(&native, min_save);
    assert_fields(&expected, fields, true);

    fs::write(ares.join(SOURCE), input).unwrap();
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args),
        Some(0),
        "{}",
        ares.display()
    );
    let actual = output_settings(&ares, min_save);
    assert!(
        actual == expected,
        "whole raw settings differ: {}",
        root.display()
    );
}

fn saved_input(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let source = root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    write_saved_input(runner, &source);
    fs::read(source.join(SOURCE)).unwrap()
}

fn project_with_fields(source: &[u8], fields: Fields, dir: &Path) -> Vec<u8> {
    let archive = rewrite_project(source, |name, text| {
        if name != SETTINGS_MEMBER {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        let config = config.as_object_mut().unwrap();
        for (key, fixture) in HOST_STRINGS {
            config.remove(key);
            if let Some(value) = fields.host_string(fixture) {
                config.insert(key.into(), json!(value));
            }
        }
        for (key, value) in FLAGS.into_iter().zip(fields.flags()) {
            config.remove(key);
            if !matches!(fields, Fields::Omitted) {
                config.insert(key.into(), json!(value));
            }
        }
        serde_json::to_string(config).unwrap()
    });
    let path = dir.join(SOURCE);
    fs::write(&path, &archive).unwrap();
    let raw = read_members(&path)
        .into_iter()
        .find(|member| member.name == SETTINGS_MEMBER)
        .unwrap()
        .bytes;
    assert_fields(&raw, fields, false);
    archive
}

fn output_settings(dir: &Path, min_save: bool) -> Vec<u8> {
    let members = read_members(&dir.join(OUTPUT));
    assert!(members.iter().any(|member| member.name == GCODE));
    assert_eq!(
        members
            .iter()
            .filter(|member| member.name.starts_with("3D/Objects/"))
            .count(),
        usize::from(!min_save)
    );
    let raw = members
        .into_iter()
        .find(|member| member.name == SETTINGS_MEMBER)
        .unwrap()
        .bytes;
    fs::write(dir.join("project_settings.config"), &raw).unwrap();
    raw
}

fn assert_fields(raw: &[u8], fields: Fields, composed: bool) {
    let config: Value = serde_json::from_slice(raw).unwrap();
    for (key, fixture) in HOST_STRINGS {
        assert_eq!(
            config.get(key).map(|value| value.as_str().unwrap()),
            fields.host_string(fixture),
            "{key}"
        );
    }
    for (key, value) in FLAGS.into_iter().zip(fields.flags()) {
        let expected = (composed || !matches!(fields, Fields::Omitted)).then_some(value);
        assert_eq!(
            config.get(key).map(|value| value.as_str().unwrap()),
            expected,
            "{key}"
        );
    }
}
