use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

const BASE: &str = "tests/parity/object-layer-profiles/selected-plate-absent.3mf";
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

#[test]
fn unsliced_export_accepts_unknown_plate_record_tuple() {
    assert_export_matches_native("unknown", &|settings| {
        settings.replacen(
            "key=\"object_id\" value=\"2\"",
            "key=\"object_id\" value=\"99\"",
            1,
        )
    });
}

#[test]
fn unsliced_export_accepts_repeated_plate_record_tuple() {
    assert_export_matches_native("repeated", &|settings| {
        duplicate_first_instance(settings, true)
    });
}

#[test]
fn unsliced_export_accepts_repeated_zero_plate_record_tuple() {
    assert_export_matches_native("repeated-zero", &|settings| {
        duplicate_first_instance(settings, false)
    });
}

fn assert_export_matches_native(label: &str, edit: &dyn Fn(&str) -> String) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    let source = fs::read(repo_root().join(BASE)).unwrap();
    let input = with_edited_settings(&source, edit);
    let native = export(&root, "native", runner.bin(), &input);
    let ares = export(&root, "ares", Path::new(env!("CARGO_BIN_EXE_ares")), &input);
    // Split-member order is not stable upstream (the exporter's
    // object map iterates in allocation order), so compare payloads
    // by member name; membership itself is in the plate records.
    let mut native = native;
    let mut ares = ares;
    native.sort_by(|left, right| left.0.cmp(&right.0));
    ares.sort_by(|left, right| left.0.cmp(&right.0));
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
}

fn duplicate_first_instance(settings: &str, keep_label: bool) -> String {
    let start = settings.find("<model_instance>").unwrap();
    let end =
        settings[start..].find("</model_instance>").unwrap() + start + "</model_instance>".len();
    let block = &settings[start..end];
    let copy = if keep_label {
        block.to_owned()
    } else {
        block.replace(
            "key=\"identify_id\" value=\"15\"",
            "key=\"identify_id\" value=\"0\"",
        )
    };
    format!("{}{}{}", &settings[..end], copy, &settings[end..])
}

fn with_edited_settings(source: &[u8], edit: &dyn Fn(&str) -> String) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == MODEL_SETTINGS {
            bytes = edit(&String::from_utf8(bytes).unwrap()).into_bytes();
        }
        out.start_file(name, SimpleFileOptions::default()).unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn export(root: &Path, label: &str, bin: &Path, input: &[u8]) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}
