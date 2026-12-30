use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use regex::Regex;

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

pub(super) struct Case {
    pub(super) label: &'static str,
    pub(super) fixture: &'static str,
    pub(super) args: &'static [&'static str],
    pub(super) input: bool,
}

pub(super) struct Observed {
    pub(super) code: Option<i32>,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: Vec<u8>,
    pub(super) files: BTreeMap<String, Vec<u8>>,
}

pub(super) fn compare(case: Case) -> Option<PathBuf> {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return None;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-random-{}-", case.label))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = run_side(runner.bin(), &root, "native", &case);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &case);
    assert_eq!(
        ares.code,
        native.code,
        "{}: exit; native stderr={}; ares stderr={}; {root:?}",
        case.label,
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{}: stderr differs; {root:?}",
        case.label
    );
    assert_eq!(
        ares.stdout, native.stdout,
        "{}: stdout differs; {root:?}",
        case.label
    );
    assert_files_equal(&case, &root, &native.files, &ares.files);
    Some(root)
}

pub(super) fn compare_help(case: Case) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-random-{}-", case.label))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = run_side(runner.bin(), &root, "native", &case);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &case);
    assert_eq!(ares.code, native.code, "{}: exit; {root:?}", case.label);
    assert_eq!(
        ares.stderr, native.stderr,
        "{}: stderr differs; {root:?}",
        case.label
    );
    assert!(
        native.stdout.starts_with(b"OrcaSlicer-2.5.5:"),
        "{}: native help; {root:?}",
        case.label
    );
    assert!(
        ares.stdout
            .windows(b"Usage: ares".len())
            .any(|w| w == b"Usage: ares"),
        "{}: ares help; {root:?}",
        case.label
    );
    assert_files_equal(&case, &root, &native.files, &ares.files);
}

fn assert_files_equal(
    case: &Case,
    root: &Path,
    native: &BTreeMap<String, Vec<u8>>,
    ares: &BTreeMap<String, Vec<u8>>,
) {
    let native_inventory: Vec<_> = native.keys().collect();
    let ares_inventory: Vec<_> = ares.keys().collect();
    assert_eq!(
        ares_inventory, native_inventory,
        "{}: files differ; {root:?}",
        case.label
    );
    for (path, bytes) in native {
        let other = &ares[path];
        if path.ends_with("result.json") {
            assert!(
                result_comparison_bytes(other) == result_comparison_bytes(bytes),
                "{}: {path} differs; {root:?}",
                case.label
            );
        } else if path.ends_with(".log") {
            let native_log = normalize_log(bytes, &root.join("native/cwd"));
            let ares_log = normalize_log(other, &root.join("ares/cwd"));
            assert_eq!(
                ares_log, native_log,
                "{}: {path} differs; {root:?}",
                case.label
            );
        } else {
            assert_eq!(other, bytes, "{}: {path} differs; {root:?}", case.label);
        }
    }
}

fn run_side(bin: &Path, root: &Path, engine: &str, case: &Case) -> Observed {
    let run = root.join(engine);
    let cwd = run.join("cwd");
    fs::create_dir_all(&cwd).unwrap();
    let presets = cwd.join("presets");
    fs::create_dir(&presets).unwrap();
    let fixtures = crate::runner::repo_root().join("tests/parity");
    for name in ["machine.json", "process.json", "filament.json"] {
        fs::copy(fixtures.join("arachne").join(name), presets.join(name)).unwrap();
    }
    let input_name = Path::new(case.fixture).file_name().unwrap();
    fs::copy(fixtures.join(case.fixture), cwd.join(input_name)).unwrap();
    let tmp = run.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(run.join("app"));
    let mut command = Command::new(bin);
    command
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .args(case.args);
    if case.input {
        command.arg(input_name);
    }
    let output = command.output().unwrap();
    let mut files = BTreeMap::new();
    visit(&cwd, &cwd, &mut files, input_name.to_str().unwrap());
    Observed {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
        files,
    }
}

fn visit(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>, input: &str) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .to_string();
        if path.is_dir() {
            if relative != "presets" {
                visit(root, &path, files, input);
            }
        } else if relative != input {
            files.insert(relative, fs::read(&path).unwrap());
        }
    }
}

fn normalize_log(bytes: &[u8], cwd: &Path) -> Vec<String> {
    const GL_LINES: [&str; 3] = [
        "error_code 65550, description: Failed to detect any supported platform",
        "glfwInit return error, Error code: 65550, Error: Failed to detect any supported platform",
        "OpenGL context unavailable; skip thumbnail generating",
    ];
    let text = String::from_utf8_lossy(bytes);
    let text = text.replace(cwd.to_string_lossy().as_ref(), "<CWD>");
    let resources =
        Regex::new(r"(?i)[^\s]*?(?:[\\/]resources[\\/]|[\\/]share[\\/]OrcaSlicer[\\/])").unwrap();
    let text = resources.replace_all(&text, "<RESOURCES>/");
    let temp = Regex::new(r"(?i)[^\s]*?[\\/]orcaslicer_[0-9]+[^\s]*").unwrap();
    let text = temp.replace_all(&text, "<TEMP>");
    let time = Regex::new(
        r"\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}(?:\.\d+)?|\b\d{2}:\d{2}:\d{2}(?:\.\d+)?\b",
    )
    .unwrap();
    let text = time.replace_all(&text, "<TIME>");
    let thread = Regex::new(r"\[[^\]]*(?:thread|Thread|tid)[^\]]*\]|\(thread [^)]*\)").unwrap();
    let text = thread.replace_all(&text, "<THREAD>");
    let addr = Regex::new(r"0x[0-9a-fA-F]+").unwrap();
    let text = addr.replace_all(&text, "<ADDR>");
    text.lines()
        .filter(|line| !GL_LINES.contains(line))
        .map(str::to_owned)
        .collect()
}
