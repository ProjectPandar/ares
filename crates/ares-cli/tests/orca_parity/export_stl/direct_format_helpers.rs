use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::default_placement::{inventory, report};
use super::{run_inputs, write_native_presets};
use crate::OrcaRunner;

pub(super) const OBJ: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/cube.obj");
pub(super) const AMF_UNNAMED: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/cube.amf");
pub(super) const AMF_NAMED: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/named.amf");
pub(super) const AMF_SHIFTED: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/shifted.amf");
pub(super) const AMF_MULTI: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/multi.amf");
pub(super) const DRC_VALID: &[u8] =
    include_bytes!("../../../../../tests/parity/drc/cube_edgebreaker.drc");
pub(super) const DRC_INVALID: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.drc");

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

pub(super) fn case(
    with_presets: bool,
    extra: &'static [&'static str],
    plural: bool,
    slice_route: bool,
) -> Case {
    Case {
        with_presets,
        extra,
        plural,
        slice_route,
    }
}

pub(super) fn runner() -> Option<OrcaRunner> {
    OrcaRunner::from_env().unwrap()
}

pub(super) fn run_pair(
    runner: &OrcaRunner,
    label: &str,
    filename: &str,
    input: &[u8],
    case: &Case,
) -> (Side, Side) {
    let root = runner.work_dir();
    fs::write(root.join(filename), input).unwrap();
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
        if case.slice_route {
            if !native {
                command.arg("slice");
            }
        } else {
            command.arg("--logfile").arg(&log);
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
        let input_arg = format!("../{filename}");
        command.arg(&input_arg);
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
    (filename, input): (&str, &[u8]),
    case: &Case,
    expected: &[&str],
) -> (Side, Side) {
    let (native, ares) = run_pair(runner, label, filename, input, case);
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

pub(super) fn assert_unnamed_warning(
    runner: &OrcaRunner,
    label: &str,
    filename: &str,
    index: usize,
    sides: &[&Side],
) {
    let resolved = runner.work_dir().join(filename);
    let line = format!(
        "its_write_stl_binary: Couldn't open out/stl/obj_{index}_{}.stl for writing",
        resolved.display()
    );
    for side in sides {
        assert!(
            side.log.lines().any(|entry| entry == line),
            "{label}: {}",
            side.log
        );
    }
}

pub(super) fn compare_error(
    runner: &OrcaRunner,
    label: &str,
    (filename, input): (&str, &[u8]),
    slice_route: bool,
    message: &str,
) {
    let case = case(
        false,
        &["--arrange", "0", "--orient", "0"],
        false,
        slice_route,
    );
    let (native, ares) = run_pair(runner, label, filename, input, &case);
    let expected_code = if cfg!(unix) { 250 } else { -6 };
    assert_eq!(native.code, Some(expected_code), "{label}");
    assert_eq!(ares.code, native.code, "{label}");
    let resolved = runner.work_dir().join(filename);
    let expected = format!("{}: {message}\n", resolved.display());
    assert_eq!(
        native.stderr,
        expected.as_bytes(),
        "{label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "{label}");
    assert_eq!(ares.stdout, native.stdout, "{label}");
    // Native's default logger creates 00000.log when the STL reader logs the
    // .oltp wrong-size failure without an explicit --logfile.
    let native_files: Vec<_> = native
        .files
        .iter()
        .filter(|path| !(slice_route && path.as_os_str() == "00000.log"))
        .collect();
    assert!(native_files.is_empty(), "{label}: {native_files:?}");
    assert!(ares.files.is_empty(), "{label}");
    assert!(!native.dir.join("out").exists(), "{label}");
    assert!(!ares.dir.join("out").exists(), "{label}");
}

pub(super) fn scale_obj(input: &[u8], factor: f64) -> Vec<u8> {
    let text = std::str::from_utf8(input).unwrap();
    let mut output = String::with_capacity(text.len());
    for line in text.lines() {
        if let Some(values) = line.strip_prefix("v ") {
            let values: Vec<String> = values
                .split_whitespace()
                .map(|value| format!("{:.12}", value.parse::<f64>().unwrap() * factor))
                .collect();
            output.push_str(&format!("v {}\n", values.join(" ")));
        } else {
            output.push_str(line);
            output.push('\n');
        }
    }
    output.into_bytes()
}

pub(super) fn scale_amf(input: &[u8], factor: f64) -> Vec<u8> {
    let text = std::str::from_utf8(input).unwrap();
    let mut output = text.to_owned();
    for tag in ["x", "y", "z"] {
        let mut rebuilt = String::with_capacity(output.len());
        let mut rest = output.as_str();
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        while let Some(start) = rest.find(&open) {
            let (before, tag_and_after) = rest.split_at(start);
            rebuilt.push_str(before);
            let value_start = &tag_and_after[open.len()..];
            let Some(end) = value_start.find(&close) else {
                rebuilt.push_str(tag_and_after);
                rest = "";
                break;
            };
            let value: f64 = value_start[..end].parse().unwrap();
            rebuilt.push_str(&format!("{open}{:.12}{close}", value * factor));
            rest = &value_start[end + close.len()..];
        }
        rebuilt.push_str(rest);
        output = rebuilt;
    }
    output.into_bytes()
}

pub(super) const VALID_OLTP: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/valid.oltp");
pub(super) const VALID_GLTF: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/valid.gltf");
pub(super) const VALID_GLB: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/valid.glb");
pub(super) const VALID_SVG: &[u8] =
    include_bytes!("../../../../../tests/parity/export-stl-direct/square.svg");

pub(super) const ASSIMP_REFUSAL: &str = "Assimp import pipeline is not ported; byte-exact geometry requires Triangulate, PreTransformVertices, SortByPType, and vertex merge/compaction";
pub(super) const SVG_REFUSAL: &str = "NanoSVG/Clipper/OCCT import pipeline is not ported; byte-exact geometry requires NanoSVG curve flattening, Clipper offset/union, and OCCT prism tessellation";

pub(super) struct RefusalCase<'a> {
    pub(super) filename: &'a str,
    pub(super) input: &'a [u8],
    pub(super) reason: &'a str,
    pub(super) native_accepts: bool,
}

pub(super) fn compare_typed_refusal(
    runner: &OrcaRunner,
    label: &str,
    refusal: RefusalCase<'_>,
    case: &Case,
) -> (Side, Side) {
    let (native, ares) = run_pair(runner, label, refusal.filename, refusal.input, case);
    if refusal.native_accepts {
        assert_eq!(
            native.code,
            Some(0),
            "{label}: Native rejected accepted input: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert_eq!(native.stderr, b"", "{label}: Native stderr");
        let report = report(&fs::read(native.dir.join("out/result.json")).unwrap());
        assert_eq!(report["return_code"], 0, "{label}: Native report");
    } else {
        assert_ne!(
            native.code,
            Some(0),
            "{label}: Native unexpectedly accepted"
        );
    }
    let extension = refusal
        .filename
        .rsplit_once('.')
        .map_or(refusal.filename, |(_, extension)| extension);
    let expected_stderr = format!(
        "Invalid parameters to the slicer. unsupported model format .{extension}: {}\n",
        refusal.reason
    );
    let expected_code = if cfg!(unix) { 254 } else { -2 };
    assert_eq!(ares.code, Some(expected_code), "{label}: {expected_stderr}");
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr),
        expected_stderr,
        "{label}"
    );
    let expected_stdout: &[u8] = if cfg!(unix) {
        b"run found error, return -2, exit...\n"
    } else {
        b"run found error, exit\n"
    };
    assert_eq!(ares.stdout, expected_stdout, "{label}");
    assert!(ares.files.is_empty(), "{label}: {:?}", ares.files);
    assert!(!ares.dir.join("out").exists(), "{label}");
    (native, ares)
}
