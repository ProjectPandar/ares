use std::{fs, path::Path, process::Command};

use super::saved_template::artifact_dir;
use crate::{
    case_support::cli_no_check::inventory,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const CUBE: &str = "mesh-edge-pairing/cube-control.3mf";
const X1C: &str = "adaptive-cubic-bodies/x1c-stock.3mf";

#[test]
fn arrange_and_load_slicedata_warning_logs_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (fixture, flags) in [
        (
            CUBE,
            &[
                "--debug",
                "2",
                "--slice",
                "1",
                "--repetitions",
                "2",
                "--load-slicedata",
                "cache",
            ][..],
        ),
        (CUBE, &["--debug", "2", "--slice", "1", "--arrange", "1"]),
        (
            CUBE,
            &["--debug", "2", "--slice", "1", "--repetitions", "2"],
        ),
        (
            X1C,
            &[
                "--debug",
                "2",
                "--slice",
                "1",
                "--repetitions",
                "2",
                "--load-slicedata",
                "cache",
            ],
        ),
    ] {
        compare(&runner, fixture, flags);
    }
}

#[test]
fn load_slicedata_conflict_log_controls_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (fixture, flags) in [
        (
            CUBE,
            &[
                "--debug",
                "1",
                "--slice",
                "1",
                "--repetitions",
                "2",
                "--load-slicedata",
                "cache",
            ][..],
        ),
        (
            CUBE,
            &[
                "--debug",
                "2",
                "--logfile",
                "custom.log",
                "--slice",
                "1",
                "--repetitions",
                "2",
                "--load-slicedata",
                "cache",
            ],
        ),
        (
            CUBE,
            &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--repetitions",
                "2",
                "--load-slicedata",
                "cache",
            ],
        ),
    ] {
        compare(&runner, fixture, flags);
    }
}

fn compare(runner: &OrcaRunner, fixture: &str, flags: &[&str]) {
    let root = artifact_dir("saved-project-arrange-");
    let bytes = fs::read(repo_root().join("tests/parity").join(fixture)).unwrap();
    let argv = [flags, &["--outputdir", "out", "input.3mf"]].concat();
    let mut outputs = Vec::new();
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let work = root.join(side);
        let cwd = work.join("cwd");
        let tmp = work.join("tmp");
        let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::create_dir_all(&tmp).unwrap();
        fs::write(cwd.join("input.3mf"), &bytes).unwrap();
        let output = Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env("LC_ALL", "C")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(&argv)
            .output()
            .unwrap();
        outputs.push((side, cwd, output));
    }
    let (_, native_cwd, native_out) = &outputs[0];
    let (_, ares_cwd, ares_out) = &outputs[1];
    assert_eq!(native_out.status.code(), ares_out.status.code(), "{root:?}");
    assert_eq!(ares_out.stdout, native_out.stdout, "{root:?}");
    assert_eq!(ares_out.stderr, native_out.stderr, "{root:?}");
    assert_eq!(inventory(ares_cwd), inventory(native_cwd), "{root:?}");
    let report = native_cwd.join("out/result.json");
    if report.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
            result_comparison_bytes(&fs::read(&report).unwrap()),
            "{root:?}"
        );
    }
    let log_name = flags
        .windows(2)
        .find(|pair| pair[0] == "--logfile")
        .map_or("00000.log", |pair| pair[1]);
    let read = |cwd: &Path| {
        fs::read_to_string(cwd.join(log_name))
            .ok()
            .map(|text| normalize_log(&text))
    };
    assert_eq!(read(ares_cwd), read(native_cwd), "{root:?}: {argv:?}");
}

fn normalize_log(text: &str) -> String {
    let mut normalized = text.to_owned();
    let resources =
        regex::Regex::new(r"[^\s]+?(?:/resources|/share/OrcaSlicer)(/profiles/BBL/)").unwrap();
    normalized = resources
        .replace_all(&normalized, "<RESOURCES>$1")
        .into_owned();
    let timestamp = regex::Regex::new(r"\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}(\.\d+)?").unwrap();
    let address = regex::Regex::new(r"0x[0-9a-fA-F]+").unwrap();
    address
        .replace_all(&timestamp.replace_all(&normalized, "<TIME>"), "<ADDR>")
        .into_owned()
}
