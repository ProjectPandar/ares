//! Shared 3MF/preset fixture builders and Native-vs-Ares runner for `--info`
//! substitution parity tests.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

const BASE_3MF: &str = "tests/parity/export-stl-saved-project/saved.3mf";
pub(super) const STL_BYTES: &[u8] =
    include_bytes!("../../../../../tests/parity/irregular-tetrahedron.stl");

#[derive(Default)]
pub(super) struct SavedPatch<'a> {
    pub object: &'a [(&'a str, &'a str)],
    pub part: &'a [(&'a str, &'a str)],
    pub range: Option<(u32, &'a [(&'a str, &'a str)])>,
    pub project: &'a [(&'a str, &'a str)],
}

pub(super) fn build_saved(patch: &SavedPatch<'_>) -> Vec<u8> {
    let source = fs::read(repo_root().join(BASE_3MF)).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut zout = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zin.len() {
        let mut entry = zin.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/model_settings.config" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            if !patch.object.is_empty() {
                let inserted: String = patch
                    .object
                    .iter()
                    .map(|(k, v)| format!("\n    <metadata key=\"{k}\" value=\"{v}\"/>"))
                    .collect();
                let anchor = r#"<metadata key="name" value="cube10.stl"/>"#;
                assert!(xml.contains(anchor));
                xml = xml.replacen(anchor, &format!("{anchor}{inserted}"), 1);
            }
            if !patch.part.is_empty() {
                let inserted: String = patch
                    .part
                    .iter()
                    .map(|(k, v)| format!("\n      <metadata key=\"{k}\" value=\"{v}\"/>"))
                    .collect();
                let anchor = r#"<part id="1" subtype="normal_part">"#;
                assert!(xml.contains(anchor));
                xml = xml.replacen(anchor, &format!("{anchor}{inserted}"), 1);
            }
            zout.start_file(name, SimpleFileOptions::default()).unwrap();
            zout.write_all(xml.as_bytes()).unwrap();
        } else if name == "Metadata/project_settings.config" && !patch.project.is_empty() {
            let mut cfg: Value = serde_json::from_reader(&mut entry).unwrap();
            for &(key, value) in patch.project {
                cfg[key] = json!(value);
            }
            zout.start_file(name, SimpleFileOptions::default()).unwrap();
            serde_json::to_writer(&mut zout, &cfg).unwrap();
        } else {
            zout.raw_copy_file(entry).unwrap();
        }
    }
    if let Some((object_id, options)) = patch.range {
        write_layer_ranges(&mut zout, object_id, options);
    }
    zout.finish().unwrap().into_inner()
}

pub(super) fn build_plain(
    object_meta: &[(&str, &str)],
    range: Option<(u32, &[(&str, &str)])>,
) -> Vec<u8> {
    let source = fs::read(repo_root().join(BASE_3MF)).unwrap();
    let mut zin = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut zout = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zin.len() {
        let mut entry = zin.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name.starts_with("Metadata/") {
            continue;
        }
        if name == "3D/3dmodel.model" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let filtered: String = xml
                .lines()
                .filter(|line| {
                    let trimmed = line.trim_start();
                    !trimmed.starts_with(r#"<metadata name="Application">"#)
                        && !trimmed.starts_with(r#"<metadata name="OrcaSlicer">"#)
                        && !trimmed.starts_with(r#"<metadata name="BambuStudio:3mfVersion">"#)
                })
                .map(|line| format!("{line}\n"))
                .collect();
            zout.start_file(name, SimpleFileOptions::default()).unwrap();
            zout.write_all(filtered.as_bytes()).unwrap();
        } else {
            zout.raw_copy_file(entry).unwrap();
        }
    }
    let meta_xml: String = object_meta
        .iter()
        .map(|(k, v)| format!("\n    <metadata key=\"{k}\" value=\"{v}\"/>"))
        .collect();
    let ms_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n  <object id=\"2\">\n    <metadata key=\"name\" value=\"cube10.stl\"/>{meta_xml}\n  </object>\n</config>\n"
    );
    zout.start_file(
        "Metadata/model_settings.config",
        SimpleFileOptions::default(),
    )
    .unwrap();
    zout.write_all(ms_xml.as_bytes()).unwrap();
    if let Some((object_id, options)) = range {
        write_layer_ranges(&mut zout, object_id, options);
    }
    zout.finish().unwrap().into_inner()
}

fn write_layer_ranges(
    zout: &mut ZipWriter<Cursor<Vec<u8>>>,
    object_id: u32,
    options: &[(&str, &str)],
) {
    let body: String = options
        .iter()
        .map(|(k, v)| format!("\n   <option opt_key=\"{k}\">{v}</option>"))
        .collect();
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>\n <object id=\"{object_id}\">\n  <range min_z=\"0\" max_z=\"5\">{body}\n  </range>\n </object>\n</objects>"
    );
    zout.start_file(
        "Metadata/layer_config_ranges.xml",
        SimpleFileOptions::default(),
    )
    .unwrap();
    zout.write_all(xml.as_bytes()).unwrap();
}

pub(super) fn patch_json_file(path: &Path, entries: &[(&str, Value)]) {
    let mut doc: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    for (k, v) in entries {
        doc[*k] = v.clone();
    }
    fs::write(path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
}

pub(super) fn case_dir(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("cli-info-sub-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
}

fn run_side(base: &Path, side: &str, bin: &Path, args: &[String]) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = base.join(format!("{side}-app"));
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .arg("--debug")
            .arg("0")
            .args(args),
    );
    (output, cwd)
}

fn normalize_text(text: &str, cwd: &Path, base: &Path) -> String {
    text.replace(&cwd.display().to_string(), "<cwd>")
        .replace(&base.display().to_string(), "<base>")
}

fn warning_lines(output: &Output, cwd: &Path, base: &Path) -> Vec<String> {
    std::str::from_utf8(&output.stderr)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("warning: "))
        .map(|line| normalize_text(line, cwd, base))
        .collect()
}

fn normalized_result_json(cwd: &Path, base: &Path) -> String {
    let raw = result_comparison_bytes(&fs::read(cwd.join("out/result.json")).unwrap());
    normalize_text(&String::from_utf8(raw).unwrap(), cwd, base)
}

pub(super) fn compare_info_case(
    case: &str,
    expected_code: i32,
    prepare_cwd: impl Fn(&Path),
    args: &[String],
) -> Vec<String> {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let dir = case_dir(case);
    let base = dir.path();
    let native_cwd = base.join("native");
    let ares_cwd = base.join("ares");
    fs::create_dir_all(&native_cwd).unwrap();
    fs::create_dir_all(&ares_cwd).unwrap();
    prepare_cwd(&native_cwd);
    prepare_cwd(&ares_cwd);

    let (native, native_dir) = run_side(base, "native", runner.bin(), args);
    assert_eq!(
        native.status.code(),
        Some(expected_code),
        "Native {case} stderr: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(base, "ares", Path::new(env!("CARGO_BIN_EXE_ares")), args);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares {case} exit code differed; stderr: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        normalize_text(&String::from_utf8_lossy(&ares.stdout), &ares_dir, base),
        normalize_text(&String::from_utf8_lossy(&native.stdout), &native_dir, base),
        "{case}: stdout mismatch"
    );
    let native_warnings = warning_lines(&native, &native_dir, base);
    let ares_warnings = warning_lines(&ares, &ares_dir, base);
    assert_eq!(
        ares_warnings, native_warnings,
        "{case}: stderr substitution warnings mismatch"
    );
    assert_eq!(
        normalized_result_json(&ares_dir, base),
        normalized_result_json(&native_dir, base),
        "{case}: result.json mismatch"
    );
    native_warnings
}

pub(super) fn saved_all_three_sources() -> Vec<u8> {
    build_saved(&SavedPatch {
        project: &[
            ("sparse_infill_pattern", "bogus_dup"),
            ("wall_sequence", "bogus_proj_wall"),
        ],
        object: &[
            ("sparse_infill_pattern", "bogus_dup"),
            ("bottom_surface_pattern", "bogus_obj_pat"),
            ("detect_thin_wall", "bogus_obj_bool"),
        ],
        part: &[
            ("top_surface_pattern", "bogus_part_pat"),
            ("precise_seam_config:seam_position", "bogus_dormant_seam"),
        ],
        range: Some((
            1,
            &[
                ("sparse_infill_pattern", "bogus_dup"),
                ("enable_support", "bogus_lcr_bool"),
            ],
        )),
    })
}

pub(super) fn args_vec(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}
