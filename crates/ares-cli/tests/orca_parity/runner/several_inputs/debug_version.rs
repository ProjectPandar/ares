//! Dual-lane parity coverage for `--debug 2` startup version logging across
//! non-slice CLI actions (`OrcaSlicer.cpp:1524-1538`).
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{orca_job_appdir, runner::OrcaRunner};

const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const E3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const EXPECTED_LINE: &str = "cli mode, Current OrcaSlicer Version 2.5.0";

struct DebugFixtures {
    root: PathBuf,
    job: PathBuf,
    stl: PathBuf,
    e3: PathBuf,
}

impl DebugFixtures {
    fn create(prefix: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let dir = root.join("in");
        fs::create_dir(&dir).unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            fs::write(&path, bytes).unwrap();
            path
        };
        Self {
            job: orca_job_appdir::job_appdir(root.join("native-job")),
            stl: write("cube10.stl", STL),
            e3: write("orca_cli_ender3.3mf", E3),
            root,
        }
    }
}

fn run_with_log(
    bin: &Path,
    job: &Path,
    cwd: &Path,
    args: &[&str],
    input: &Path,
) -> (Option<i32>, Option<String>) {
    fs::create_dir_all(cwd.join("out")).unwrap();
    let mut cmd = Command::new(bin);
    cmd.current_dir(cwd).args(args).arg(input);
    let output = if crate::runner::native_command::is_native(bin) {
        cmd.env("ORCA_250_JOB_APPDIR", job)
            .env("ORCA_JOB_APPDIR", job);
        crate::runner::native_command::run(&mut cmd, &cwd.with_extension("capture"))
    } else {
        cmd.output().unwrap()
    };
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
    let log = fs::read_to_string(cwd.join("00000.log")).ok();
    (output.status.code(), log)
}

#[test]
fn debug_level_two_emits_startup_version_across_non_slice_actions() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = DebugFixtures::create("cli-ops-debug2-version-");

    let cases: &[(&str, &[&str], &Path, bool)] = &[
        (
            "debug2-stl-info",
            &["--debug", "2", "--info", "--outputdir", "out"],
            fx.stl.as_path(),
            true,
        ),
        (
            "debug2-stl-inspect-mesh",
            &["--debug", "2", "--inspect-mesh", "--outputdir", "out"],
            fx.stl.as_path(),
            true,
        ),
        (
            "debug2-stl-export-stl",
            &["--debug", "2", "--export-stl", "--outputdir", "out"],
            fx.stl.as_path(),
            true,
        ),
        (
            "debug2-stl-info-export-stl",
            &[
                "--debug",
                "2",
                "--info",
                "--export-stl",
                "--outputdir",
                "out",
            ],
            fx.stl.as_path(),
            true,
        ),
        (
            "debug2-3mf-info",
            &["--debug", "2", "--info", "--outputdir", "out"],
            fx.e3.as_path(),
            true,
        ),
        (
            "debug2-3mf-inspect-mesh",
            &["--debug", "2", "--inspect-mesh", "--outputdir", "out"],
            fx.e3.as_path(),
            true,
        ),
        (
            "debug2-3mf-export-stl",
            &["--debug", "2", "--export-stl", "--outputdir", "out"],
            fx.e3.as_path(),
            true,
        ),
        (
            "debug2-3mf-export-3mf",
            &[
                "--debug",
                "2",
                "--export-3mf",
                "o.3mf",
                "--outputdir",
                "out",
            ],
            fx.e3.as_path(),
            true,
        ),
        (
            "debug2-3mf-info-export-stl",
            &[
                "--debug",
                "2",
                "--info",
                "--export-stl",
                "--outputdir",
                "out",
            ],
            fx.e3.as_path(),
            true,
        ),
        (
            "debug1-stl-info",
            &["--debug", "1", "--info", "--outputdir", "out"],
            fx.stl.as_path(),
            false,
        ),
        (
            "debug0-stl-info",
            &["--debug", "0", "--info", "--outputdir", "out"],
            fx.stl.as_path(),
            false,
        ),
    ];

    for &(label, args, input, expect_version) in cases {
        let dir = fx.root.join(label);
        let (native_rc, native_log) =
            run_with_log(runner.bin(), &fx.job, &dir.join("native"), args, input);
        let (ares_rc, ares_log) = run_with_log(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &fx.job,
            &dir.join("ares"),
            args,
            input,
        );
        assert_eq!(native_rc, Some(0), "{label} native rc at {dir:?}");
        assert_eq!(ares_rc, native_rc, "{label} ares rc at {dir:?}");
        if expect_version {
            let native_log = native_log.as_deref().unwrap_or_else(|| {
                panic!("{label}: native did not create 00000.log at {dir:?}");
            });
            assert_eq!(
                native_log.lines().next(),
                Some(EXPECTED_LINE),
                "{label}: native 00000.log first line: {native_log:?}"
            );
            let ares_log = ares_log.as_deref().unwrap_or_else(|| {
                panic!("{label}: ares did not create 00000.log at {dir:?}");
            });
            assert_eq!(
                ares_log.lines().next(),
                Some(EXPECTED_LINE),
                "{label}: ares 00000.log first line: {ares_log:?}"
            );
            assert_eq!(
                ares_log
                    .lines()
                    .filter(|&line| line == EXPECTED_LINE)
                    .count(),
                native_log
                    .lines()
                    .filter(|&line| line == EXPECTED_LINE)
                    .count(),
                "{label}: startup version count differs at {dir:?}\nnative={native_log:?}\nares={ares_log:?}"
            );
        } else {
            assert_eq!(native_log, None, "{label}: native wrote 00000.log");
            assert_eq!(ares_log, None, "{label}: ares wrote 00000.log");
        }
    }
}
