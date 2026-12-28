use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::default_placement::{inventory, report};
use super::{run_inputs, write_native_presets};
use crate::OrcaRunner;

pub(super) const SAVED: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-saved-project/saved.3mf");
pub(super) const SAVED_CUT: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-saved-project/saved-cut.3mf");
pub(super) const SAVED_EMPTY: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-saved-project/saved-empty.3mf");
pub(super) const SAVED_UNNAMED: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-saved-project/saved-unnamed.3mf");
pub(super) const SAVED_UNNAMED_OBJ: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-saved-project/saved-unnamed-obj.3mf");

pub(super) struct Side {
    pub(super) dir: PathBuf,
    pub(super) code: Option<i32>,
    pub(super) stderr: Vec<u8>,
    pub(super) stdout: Vec<u8>,
    pub(super) files: Vec<PathBuf>,
    pub(super) log: String,
}

pub(super) struct Case {
    pub(super) with_presets: bool,
    pub(super) extra: &'static [&'static str],
    pub(super) plural: bool,
    pub(super) slice_route: bool,
}

pub(super) fn runner() -> Option<OrcaRunner> {
    OrcaRunner::from_env().unwrap()
}

pub(super) fn run_pair(
    runner: &OrcaRunner,
    label: &str,
    input: &[u8],
    case: &Case,
) -> (Side, Side) {
    let root = runner.work_dir();
    fs::write(root.join("input.3mf"), input).unwrap();
    write_native_presets(root);
    let run = |side: &str, binary: &Path, native: bool| {
        let dir = root.join(format!("{label}-{side}"));
        fs::create_dir(&dir).unwrap();
        let log = root.join(format!("{label}-{side}.log"));
        let mut command = Command::new(binary);
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        if !case.slice_route {
            command.arg("--logfile").arg(&log);
        } else if !native {
            command.arg("slice");
        }
        if case.with_presets {
            command.args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
            ]);
        }
        if case.plural {
            command.args(["--outputdir", "out", "--export-stls", "out/plurals"]);
        } else {
            command.args(["--outputdir", "out", "--export-stl"]);
        }
        command.args(case.extra);
        let input_arg = "../input.3mf";
        command.arg(input_arg);
        let (code, stderr) = run_inputs(
            command.as_std_mut(),
            &dir,
            side,
            &[input_arg],
            &dir.join("tmp"),
        );
        let stdout = fs::read(dir.with_extension("stdout")).unwrap();
        let files = inventory(&dir);
        let log = fs::read_to_string(log).unwrap_or_default();
        Side {
            dir,
            code,
            stderr,
            stdout,
            files,
            log,
        }
    };
    let native = run("native", runner.bin(), true);
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")), false);
    (native, ares)
}

pub(super) fn compare_success(
    runner: &OrcaRunner,
    label: &str,
    input: &[u8],
    case: &Case,
    expected: &[&str],
) -> (Side, Side) {
    let (native, ares) = run_pair(runner, label, input, case);
    assert_eq!(
        native.code,
        Some(0),
        "{label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.code,
        native.code,
        "{label}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(native.stderr, b"", "{label}");
    assert_eq!(ares.stderr, native.stderr, "{label}");
    let expected: Vec<PathBuf> = expected.iter().map(PathBuf::from).collect();
    assert_eq!(native.files, expected, "{label} native inventory");
    assert_eq!(ares.files, expected, "{label} ares inventory");
    assert_eq!(
        report(&fs::read(native.dir.join("out/result.json")).unwrap()),
        report(&fs::read(ares.dir.join("out/result.json")).unwrap()),
        "{label} report"
    );
    for path in &expected {
        if path.ends_with("result.json") {
            continue;
        }
        let expected_bytes = fs::read(native.dir.join(path)).unwrap();
        let actual = fs::read(ares.dir.join(path)).unwrap();
        assert_eq!(actual.len(), expected_bytes.len(), "{label} {path:?}");
        assert_eq!(
            actual.iter().zip(&expected_bytes).position(|(a, b)| a != b),
            None,
            "{label} first differing byte in {path:?}"
        );
    }
    (native, ares)
}

pub(super) fn compare_unnamed(
    runner: &OrcaRunner,
    label: &str,
    input: &[u8],
    orient: &'static [&'static str],
    compare_stdout: bool,
) {
    let case = Case {
        with_presets: true,
        extra: orient,
        plural: false,
        slice_route: false,
    };
    let (native, ares) = run_pair(runner, label, input, &case);
    assert_eq!(native.code, ares.code, "{label}");
    assert_eq!(native.code, Some(0), "{label}");
    assert_eq!(native.stderr, b"", "{label}");
    assert_eq!(ares.stderr, native.stderr, "{label}");
    if compare_stdout {
        assert_eq!(ares.stdout, native.stdout, "{label} stdout");
    }
    let expected = vec![PathBuf::from("out/result.json")];
    assert_eq!(native.files, expected, "{label} native inventory");
    assert_eq!(ares.files, expected, "{label} ares inventory");
    for side in [&native, &ares] {
        assert!(side.dir.join("out/stl").is_dir(), "{label}");
        assert_eq!(
            fs::read_dir(side.dir.join("out/stl")).unwrap().count(),
            0,
            "{label}"
        );
    }
    assert_eq!(
        report(&fs::read(native.dir.join("out/result.json")).unwrap()),
        report(&fs::read(ares.dir.join("out/result.json")).unwrap()),
        "{label} report"
    );
    let resolved = runner.work_dir().join("input.3mf");
    let line = format!(
        "its_write_stl_binary: Couldn't open out/stl/obj_1_{}.stl for writing",
        resolved.display()
    );
    assert!(
        native.log.lines().any(|entry| entry == line),
        "{label}: {}",
        native.log
    );
    assert!(
        ares.log.lines().any(|entry| entry == line),
        "{label}: {}",
        ares.log
    );
}

pub(super) fn scale_saved_vertices(input: &[u8], factor: f64) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).unwrap();
        if let Ok(text) = std::str::from_utf8(&bytes)
            && text.contains("<vertex")
        {
            bytes = scale_xml_vertices(text, factor).into_bytes();
        }
        zip.start_file(&name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn scale_xml_vertices(xml: &str, factor: f64) -> String {
    let mut output = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<vertex") {
        let (before, tag_and_after) = rest.split_at(start);
        output.push_str(before);
        let Some(end) = tag_and_after.find("/>") else {
            output.push_str(tag_and_after);
            return output;
        };
        let (tag, after) = tag_and_after.split_at(end + 2);
        output.push_str(&scale_vertex_tag(tag, factor));
        rest = after;
    }
    output.push_str(rest);
    output
}

fn scale_vertex_tag(tag: &str, factor: f64) -> String {
    let mut output = String::with_capacity(tag.len());
    let mut rest = tag;
    while let Some(eq) = rest.find("=\"") {
        let (attribute, value_and_after) = rest.split_at(eq);
        output.push_str(attribute);
        output.push_str("=\"");
        let value_start = &value_and_after[2..];
        let Some(end) = value_start.find('"') else {
            output.push_str(value_and_after);
            return output;
        };
        let key = attribute.split_whitespace().last().unwrap_or_default();
        let raw = &value_start[..end];
        if matches!(key, "x" | "y" | "z") {
            let value: f64 = raw.parse().unwrap();
            output.push_str(&format!("{:.12}", value * factor));
        } else {
            output.push_str(raw);
        }
        output.push('"');
        rest = &value_start[end + 1..];
    }
    output.push_str(rest);
    output
}
