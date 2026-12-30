use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes};

use super::super::{default_placement::inventory, run_inputs};

const SAVED: &[u8] =
    include_bytes!("../../../../../../tests/parity/export-stl-saved-project/saved.3mf");
const CUBE: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const OBJECT_NAME: &str = r#"<metadata key="name" value="cube10.stl"/>"#;

struct Run {
    dir: PathBuf,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    files: Vec<PathBuf>,
    open_log: Vec<String>,
}

fn rename_saved(name: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(SAVED)).unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let entry_name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry_name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let replacement = format!(r#"<metadata key="name" value="{name}"/>"#);
            bytes = text.replacen(OBJECT_NAME, &replacement, 1).into_bytes();
        }
        zip.start_file(entry_name, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn run_side(
    root: &Path,
    (label, side): (&str, &str),
    mut command: Command,
    (args, input_arg): (&[&str], &str),
    setup: impl Fn(&Path),
) -> Run {
    let dir = root.join(format!("{label}-{side}"));
    fs::create_dir_all(&dir).unwrap();
    setup(&dir);
    let log = root.join(format!("{label}-{side}.log"));
    command
        .current_dir(&dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .arg("--logfile")
        .arg(&log)
        .args(args)
        .arg(input_arg);
    let (code, stderr) = run_inputs(
        command.as_std_mut(),
        &dir,
        side,
        &[input_arg],
        &dir.join("tmp"),
    );
    let stdout = fs::read(dir.with_extension("stdout")).unwrap();
    let files = inventory(&dir);
    let open_log = fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("its_write_stl_binary:"))
        .map(str::to_owned)
        .collect();
    Run {
        dir,
        code,
        stdout,
        stderr,
        files,
        open_log,
    }
}

fn compare(
    runner: &OrcaRunner,
    label: &str,
    args: &[&str],
    input_arg: &str,
    setup: &impl Fn(&Path),
) -> (Run, Run) {
    let root = runner.work_dir();
    let native = run_side(
        root,
        (label, "native"),
        Command::new(runner.bin()),
        (args, input_arg),
        setup,
    );
    let ares = run_side(
        root,
        (label, "ares"),
        Command::new(env!("CARGO_BIN_EXE_ares")),
        (args, input_arg),
        setup,
    );
    assert_eq!(native.code, Some(0), "{label}: native");
    assert_eq!(ares.code, native.code, "{label}: exit");
    assert_eq!(ares.stdout, native.stdout, "{label}: stdout");
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    assert_eq!(ares.files, native.files, "{label}: inventory");
    assert_eq!(ares.open_log, native.open_log, "{label}: open log");
    for path in &native.files {
        let native_bytes = fs::read(native.dir.join(path)).unwrap();
        let ares_bytes = fs::read(ares.dir.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{label}: {path:?}"
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "{label}: {path:?}");
        }
    }
    (native, ares)
}

#[test]
fn cli_export_stl_saved_project_object_names_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for (label, name) in [
        ("name-backslash", r"dir\part"),
        ("name-colon", "a:b"),
        ("name-star", "a*b"),
        ("name-slash", "a/b"),
        ("name-dotdot", "../../x"),
    ] {
        fs::write(root.join("input.3mf"), rename_saved(name)).unwrap();
        let (native, ares) = compare(
            &runner,
            label,
            &["--outputdir", "out", "--arrange", "0", "--export-stl"],
            "../input.3mf",
            &|_: &Path| {},
        );
        let separated = name.chars().any(std::path::is_separator);
        if separated {
            let stl: Vec<_> = native
                .files
                .iter()
                .filter(|path| path.extension().is_some_and(|ext| ext == "stl"))
                .collect();
            assert!(stl.is_empty(), "{label}: {stl:?}");
            assert!(!ares.open_log.is_empty(), "{label}");
        } else if cfg!(target_os = "linux") {
            let expected = PathBuf::from(format!("out/stl/obj_1_{name}.stl"));
            assert!(
                native.dir.join(&expected).is_file(),
                "{label}: {expected:?}"
            );
            assert!(ares.dir.join(&expected).is_file(), "{label}: {expected:?}");
            assert!(native.open_log.is_empty(), "{label}");
        }
    }
}

#[test]
fn cli_export_stl_input_filename_colon_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, arrange) in [("input-colon-raw", Some("0")), ("input-colon-auto", None)] {
        let args: Vec<&str> = if arrange.is_some() {
            vec!["--outputdir", "out", "--arrange", "0", "--export-stl"]
        } else {
            vec!["--outputdir", "out", "--export-stl"]
        };
        let (native, ares) = compare(&runner, label, &args, "a:b.stl", &|dir| {
            fs::write(dir.join("a:b.stl"), CUBE).unwrap()
        });
        if cfg!(target_os = "linux") {
            let expected = PathBuf::from("out/stl/obj_1_a:b.stl");
            assert!(native.dir.join(&expected).is_file(), "{label}");
            assert!(ares.dir.join(&expected).is_file(), "{label}");
            assert!(native.open_log.is_empty(), "{label}");
        }
    }
}
