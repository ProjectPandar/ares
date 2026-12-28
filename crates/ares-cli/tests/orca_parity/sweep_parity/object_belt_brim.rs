use super::{compare_slice, temp_root};

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, repo_root};

fn patched_3mf(
    source: &str,
    mut project_patch: impl FnMut(&mut Value),
    mut model_patch: impl FnMut(String) -> String,
    ranges: Option<&str>,
) -> Vec<u8> {
    let source = fs::read(repo_root().join(source)).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        entries.push((member.name().to_owned(), member.compression(), bytes));
    }
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut wrote_ranges = false;
    for (name, compression, mut bytes) in entries {
        if name == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            project_patch(&mut value);
            bytes = serde_json::to_vec(&value).unwrap();
        } else if name == "Metadata/model_settings.config" {
            bytes = model_patch(String::from_utf8(bytes).unwrap()).into_bytes();
        } else if name == "Metadata/layer_config_ranges.xml"
            && let Some(ranges) = ranges
        {
            bytes = ranges.as_bytes().to_vec();
            wrote_ranges = true;
        }
        output
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(compression),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    if let Some(ranges) = ranges
        && !wrote_ranges
    {
        output
            .start_file(
                "Metadata/layer_config_ranges.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        output.write_all(ranges.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn object_metadata(xml: String, id: &str, entries: &[(&str, &str)]) -> String {
    if entries.is_empty() {
        return xml;
    }
    let needle = format!("<object id=\"{id}\">");
    let insert = entries
        .iter()
        .map(|(key, value)| format!("<metadata key=\"{key}\" value=\"{value}\"/>"))
        .collect::<String>();
    xml.replacen(&needle, &format!("{needle}{insert}"), 1)
}

fn part_metadata(xml: String, entries: &[(&str, &str)]) -> String {
    if entries.is_empty() {
        return xml;
    }
    let insert = entries
        .iter()
        .map(|(key, value)| format!("<metadata key=\"{key}\" value=\"{value}\"/>"))
        .collect::<String>();
    xml.replacen(
        "<part id=\"1\" subtype=\"normal_part\">",
        &format!("<part id=\"1\" subtype=\"normal_part\">{insert}"),
        1,
    )
}

fn slice_case(runner: &OrcaRunner, label: &str, input: Vec<u8>) {
    let root = temp_root(&format!("belt-object-{label}-"));
    let path = root.join("input.3mf");
    fs::write(&path, input).unwrap();
    let argv: Vec<OsString> = vec![
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        path.into_os_string(),
    ];
    compare_slice(runner, &root, &argv);
}

fn export_model_settings(bin: &Path, root: &Path, label: &str, input: &[u8]) -> String {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let output = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "out.3mf", "input.3mf"]),
    );
    assert!(
        output.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = fs::read(cwd.join("out.3mf")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name("Metadata/model_settings.config").unwrap();
    let mut settings = String::new();
    member.read_to_string(&mut settings).unwrap();
    settings
}

#[test]
fn belt_brim_object_overrides_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let outer = |config: &mut Value| {
        config["brim_type"] = json!("outer_only");
    };
    for (label, source, project_patch, object_entries, part_entries, ranges) in [
        (
            "lead",
            "tests/parity/belt-placement/along.3mf",
            outer as fn(&mut Value),
            &[("leading_brim_length", "5")][..],
            &[][..],
            None,
        ),
        (
            "leadgap",
            "tests/parity/belt-placement/along.3mf",
            outer as fn(&mut Value),
            &[("leading_brim_length", "5"), ("brim_object_gap", "0.3")][..],
            &[][..],
            None,
        ),
        (
            "extra",
            "tests/parity/belt-placement/along.3mf",
            outer as fn(&mut Value),
            &[("extra_brim_width", "3")][..],
            &[][..],
            None,
        ),
        (
            "zero-over-global",
            "tests/parity/belt-placement/along.3mf",
            (|config: &mut Value| {
                config["brim_type"] = json!("outer_only");
                config["leading_brim_length"] = json!("5");
            }) as fn(&mut Value),
            &[("leading_brim_length", "0")][..],
            &[][..],
            None,
        ),
        (
            "part-metadata",
            "tests/parity/belt-placement/along.3mf",
            outer as fn(&mut Value),
            &[][..],
            &[("leading_brim_length", "5")][..],
            None,
        ),
        (
            "height-range",
            "tests/parity/object-layer-ranges/density.3mf",
            (|config: &mut Value| {
                config["belt_printer"] = json!("1");
                config["belt_slice_rotation"] = json!("x");
                config["belt_slice_rotation_angle"] = json!("45");
                config["brim_type"] = json!("outer_only");
            }) as fn(&mut Value),
            &[][..],
            &[][..],
            Some(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?><objects><object id=\"1\"><range min_z=\"1\" max_z=\"3\"><option opt_key=\"layer_height\">0.2</option><option opt_key=\"leading_brim_length\">5</option></range></object></objects>",
            ),
        ),
    ] {
        let input = patched_3mf(
            source,
            project_patch,
            |xml| part_metadata(object_metadata(xml, "2", object_entries), part_entries),
            ranges,
        );
        slice_case(&runner, label, input);
    }
    let two_objects = patched_3mf(
        "tests/parity/belt-placement/by-object.3mf",
        |config| {
            config["brim_type"] = json!("outer_only");
            config["print_sequence"] = json!("by layer");
        },
        |xml| {
            let xml = object_metadata(xml, "2", &[("leading_brim_length", "5")]);
            object_metadata(xml, "4", &[("extra_brim_width", "3")])
        },
        None,
    );
    slice_case(&runner, "two-objects", two_objects);
}

#[test]
fn export_and_web_preserve_belt_brim_object_options() {
    let input = patched_3mf(
        "tests/parity/belt-placement/along.3mf",
        |config| config["brim_type"] = json!("outer_only"),
        |xml| {
            object_metadata(
                xml,
                "2",
                &[("leading_brim_length", "5"), ("extra_brim_width", "3")],
            )
        },
        None,
    );
    if let Some(runner) = OrcaRunner::from_env().unwrap() {
        let root = temp_root("belt-object-export-");
        let native = export_model_settings(runner.bin(), &root, "native", &input);
        let ares =
            export_model_settings(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &input);
        for settings in [&native, &ares] {
            assert!(settings.contains("leading_brim_length"));
            assert!(settings.contains("extra_brim_width"));
        }
    }
    let session = ares_core::PlaterSession::load(input).unwrap();
    let options = session.project().object_options(0);
    assert_eq!(
        options.get("leading_brim_length").map(String::as_str),
        Some("5")
    );
    assert_eq!(
        options.get("extra_brim_width").map(String::as_str),
        Some("3")
    );
    let mut session = ares_core::PlaterSession::load(
        fs::read(repo_root().join("tests/parity/belt-placement/along.3mf")).unwrap(),
    )
    .unwrap();
    session
        .set_object_option(0, "leading_brim_length", Some("5"))
        .unwrap();
    session
        .set_object_option(0, "extra_brim_width", Some("3"))
        .unwrap();
    let options = session.project().object_options(0);
    assert_eq!(
        options.get("leading_brim_length").map(String::as_str),
        Some("5")
    );
    assert_eq!(
        options.get("extra_brim_width").map(String::as_str),
        Some("3")
    );
}
