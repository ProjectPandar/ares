use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::Command,
};

use super::support::{Runner, replace_members};

const SHARED: &[u8] = include_bytes!("../../../../tests/parity/shared-mesh-components.3mf");
const SAVED: &[u8] = include_bytes!("../../../../tests/parity/export-stl-saved-project/saved.3mf");

fn ares_bin() -> PathBuf {
    std::env::var_os("ARES_UNDER_TEST_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_ares")))
}

fn with_bad_paint(input: &[u8]) -> Vec<u8> {
    let archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    for name in archive.file_names() {
        if !name.ends_with(".model") {
            continue;
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
        let mut bytes = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        let Some(start) = text.find("<triangle ") else {
            continue;
        };
        let bytes = text.as_bytes();
        let mut edited = bytes[..start + "<triangle ".len()].to_vec();
        edited.extend_from_slice(b"paint_supports=\"3\" ");
        edited.extend_from_slice(&bytes[start + "<triangle ".len()..]);
        return replace_members(input, &[(name, Some(edited))]);
    }
    panic!("no triangle found");
}

fn warning_lines(
    runner: &Runner,
    binary: &Path,
    label: &str,
    files: &[(&str, &[u8])],
    args: &[&str],
) -> Vec<String> {
    let dir = runner.root().join(label);
    fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in files {
        fs::write(dir.join(name), bytes).unwrap();
    }
    let log = dir.join("run.log");
    let output = Command::new(binary)
        .current_dir(&dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .arg("--debug")
        .arg("2")
        .arg("--logfile")
        .arg(&log)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{label}: {output:?}");
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("set_triangle_from_string:"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn malformed_paint_warning_lines_match_native() {
    let Some(runner) = Runner::from_env("paint-log") else {
        return;
    };
    let single = with_bad_paint(SAVED);
    let shared = with_bad_paint(SHARED);
    struct Case<'a> {
        label: &'a str,
        files: Vec<(&'a str, &'a [u8])>,
        args: Vec<&'a str>,
    }
    let cases = [
        Case {
            label: "single",
            files: vec![("single.3mf", &single)],
            args: vec!["--info", "single.3mf"],
        },
        Case {
            label: "shared",
            files: vec![("bad.3mf", &shared)],
            args: vec!["--info", "bad.3mf"],
        },
        Case {
            label: "archive-route",
            files: vec![("plain.3mf", SAVED), ("bad.3mf", &shared)],
            args: vec!["--info", "plain.3mf", "bad.3mf"],
        },
    ];
    let ares = ares_bin();
    for Case { label, files, args } in cases {
        let native = warning_lines(
            &runner,
            runner.bin(),
            &format!("{label}-native"),
            &files,
            &args,
        );
        let ours = warning_lines(&runner, &ares, &format!("{label}-ares"), &files, &args);
        assert_eq!(ours, native, "{label}");
    }
}
