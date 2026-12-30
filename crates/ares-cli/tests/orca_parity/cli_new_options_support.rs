use crate::runner::native_command::Command;
use std::{fs, path::Path};

use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

pub(super) fn run_pair(
    name: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
    expected_rc: i32,
) -> std::path::PathBuf {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return std::path::PathBuf::new();
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-new-options-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let shared = root.join("shared");
    fs::create_dir_all(&shared).unwrap();
    for (filename, bytes) in files {
        fs::write(shared.join(filename), bytes).unwrap();
    }
    // Resolve shared fixture arguments identically for both engines so sources in
    // inspection JSON are byte-comparable despite separate working directories.
    let resolved: Vec<String> = args
        .iter()
        .map(|arg| match arg.strip_prefix("../shared/") {
            Some(relative) => shared.join(relative).to_string_lossy().into_owned(),
            None => (*arg).to_owned(),
        })
        .collect();
    let native = execute(runner.bin(), &root.join("native/cwd"), &resolved);
    let ares = execute(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares/cwd"),
        &resolved,
    );
    assert_eq!(native.status.code(), Some(expected_rc), "{name}: {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{name}: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{name}: stdout {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{name}: stderr {root:?}");
    let native_files = inventory(&root.join("native/cwd"));
    let ares_files = inventory(&root.join("ares/cwd"));
    assert_eq!(ares_files, native_files, "{name}: files {root:?}");
    for relative in &native_files {
        if relative == "out/result.json" {
            assert_eq!(
                result_comparison_bytes(&fs::read(root.join("native/cwd").join(relative)).unwrap()),
                result_comparison_bytes(&fs::read(root.join("ares/cwd").join(relative)).unwrap()),
                "{name}: report {root:?}"
            );
        } else if relative != "00000.log" {
            assert_eq!(
                fs::read(root.join("native/cwd").join(relative)).unwrap(),
                fs::read(root.join("ares/cwd").join(relative)).unwrap(),
                "{name}: file {relative} {root:?}"
            );
        }
    }
    assert!(
        !root.join("native/cwd/00000.log").exists() || root.join("ares/cwd/00000.log").exists(),
        "{name}: missing diagnostic log {root:?}"
    );
    root
}

pub(super) fn run_missing_relative_pair(name: &str, args: &[&str], expected_rc: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-new-options-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let native = execute(runner.bin(), &native_cwd, &args);
    let ares = execute(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, &args);
    assert_eq!(native.status.code(), Some(expected_rc), "{name}: {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{name}: {root:?}");
    assert_eq!(ares.stdout, native.stdout, "{name}: stdout {root:?}");
    let native_stderr = String::from_utf8(native.stderr)
        .unwrap()
        .replace(native_cwd.to_str().unwrap(), "<CWD>");
    let ares_stderr = String::from_utf8(ares.stderr)
        .unwrap()
        .replace(ares_cwd.to_str().unwrap(), "<CWD>");
    assert_eq!(ares_stderr, native_stderr, "{name}: stderr {root:?}");
    assert_eq!(
        native_stderr,
        format!("No such file: <CWD>/{}\n", args.last().unwrap())
    );
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "{name}: files {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        "{name}: report {root:?}"
    );
}

fn execute(bin: &Path, cwd: &Path, args: &[String]) -> std::process::Output {
    fs::create_dir_all(cwd.join("out")).unwrap();
    Command::new(bin)
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

fn inventory(root: &Path) -> Vec<String> {
    fn visit(root: &Path, directory: &Path, files: &mut Vec<String>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, files);
            } else {
                files.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut files = Vec::new();
    visit(root, root, &mut files);
    files.sort();
    files
}

pub(super) fn assert_diagnostic(root: &Path, message: &str) {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for engine in ["native", "ares"] {
        let log = root.join(engine).join("cwd/00000.log");
        let text = fs::read_to_string(&log).unwrap_or_default();
        assert!(text.contains(message), "{log:?}");
    }
}
