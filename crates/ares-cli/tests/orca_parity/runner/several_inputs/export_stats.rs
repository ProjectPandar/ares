//! Dual-lane parity coverage for `--export-statistics` on `--slice ... --export-3mf`
//! and `--export-stl` (`OrcaSlicer.cpp:1621-1622,7208,7345`, `bbs_3mf.hpp:37`,
//! `bbs_3mf.cpp:9066-9074`).
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::Value;
use zip::ZipArchive;

use super::first_3mf_open_errors::observe_inputs;
use crate::{orca_job_appdir, runner::OrcaRunner};

const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const OV: &[u8] = include_bytes!("../../../../../../tests/parity/overhang.stl");
const E3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const MACHINE: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/machine-same-name.json"
);
const PROCESS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/process-compatible-including.json"
);
const FILAMENT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/filament-generic-pla.json"
);

const NATIVE_GENERATOR: &str = "OrcaSlicer 2.5.0";
const ARES_GENERATOR: &str = concat!("Ares ", env!("CARGO_PKG_VERSION"));

struct StatsFixtures {
    root: PathBuf,
    job: PathBuf,
    stl: PathBuf,
    ov: PathBuf,
    e3: PathBuf,
    two_plates: PathBuf,
    machine: PathBuf,
    process: PathBuf,
    filament: PathBuf,
}

impl StatsFixtures {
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
            ov: write("overhang.stl", OV),
            e3: write("orca_cli_ender3.3mf", E3),
            two_plates: write("two-plates.3mf", TWO_PLATES),
            machine: write("machine.json", MACHINE),
            process: write("process.json", PROCESS),
            filament: write("filament.json", FILAMENT),
            root,
        }
    }
}

fn run_bin(
    bin: &Path,
    job: &Path,
    cwd: &Path,
    args: &[&str],
    inputs: &[&Path],
) -> (Option<i32>, PathBuf) {
    let out = cwd.join("out");
    fs::create_dir_all(&out).unwrap();
    let mut cmd = Command::new(bin);
    cmd.current_dir(cwd).args(args).args(inputs);
    if crate::runner::native_command::is_native(bin) {
        cmd.env("ORCA_250_JOB_APPDIR", job)
            .env("ORCA_JOB_APPDIR", job);
    }
    let output = if crate::runner::native_command::is_native(bin) {
        crate::runner::native_command::run(&mut cmd, &cwd.with_extension("capture"))
    } else {
        cmd.output().unwrap()
    };
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
    (output.status.code(), out)
}

fn parse_stats(bytes: &[u8], identity: &str, label: &str) -> Value {
    let mut value: Value = serde_json::from_slice(bytes).unwrap_or_else(|e| {
        panic!("{label}: invalid statistics json: {e}");
    });
    assert_eq!(value["generator"], identity, "{label}");
    value.as_object_mut().unwrap().remove("generator");
    value
}

fn read_zip_entries(path: &Path) -> (Vec<String>, Vec<(String, Vec<u8>)>) {
    let file = fs::File::open(path).unwrap_or_else(|e| panic!("open {path:?}: {e}"));
    let mut archive = ZipArchive::new(file).unwrap();
    let mut names = Vec::with_capacity(archive.len());
    let mut stats = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().to_owned();
        if name.starts_with("Metadata/plate_") && name.ends_with(".statistics.json") {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).unwrap();
            stats.push((name.clone(), buf));
        }
        names.push(name);
    }
    (names, stats)
}

fn assert_stats_case(
    runner: &OrcaRunner,
    fx: &StatsFixtures,
    label: &str,
    (args, inputs): (&[&str], &[&Path]),
    plates: &[u32],
) {
    let case_dir = fx.root.join(label);
    let (native_rc, native_out) = run_bin(
        runner.bin(),
        &fx.job,
        &case_dir.join("native"),
        args,
        inputs,
    );
    let (ares_rc, ares_out) = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &fx.job,
        &case_dir.join("ares"),
        args,
        inputs,
    );
    assert_eq!(native_rc, Some(0), "{label} native rc at {case_dir:?}");
    assert_eq!(ares_rc, native_rc, "{label} ares rc at {case_dir:?}");

    for &plate in plates {
        let sidecar = format!("plate_{plate}.statistics.json");
        let n_bytes = fs::read(native_out.join(&sidecar)).unwrap();
        let a_bytes = fs::read(ares_out.join(&sidecar)).unwrap_or_else(|e| {
            panic!("{label}: missing ares sidecar {sidecar} at {ares_out:?}: {e}");
        });
        assert_eq!(
            parse_stats(
                &n_bytes,
                NATIVE_GENERATOR,
                &format!("{label} native {sidecar}")
            ),
            parse_stats(&a_bytes, ARES_GENERATOR, &format!("{label} ares {sidecar}")),
            "{label} sidecar {sidecar} differs at {case_dir:?}"
        );
    }

    let (n_names, n_stats) = read_zip_entries(&native_out.join("o.3mf"));
    let (a_names, a_stats) = read_zip_entries(&ares_out.join("o.3mf"));
    assert_eq!(
        n_stats.len(),
        plates.len(),
        "{label} native 3mf stats count"
    );
    assert_eq!(
        a_stats.len(),
        n_stats.len(),
        "{label} ares 3mf stats count (names={a_names:?})"
    );
    for ((n_name, n_buf), (a_name, a_buf)) in n_stats.iter().zip(&a_stats) {
        assert_eq!(a_name, n_name, "{label} 3mf stats entry name");
        assert_eq!(
            parse_stats(
                n_buf,
                NATIVE_GENERATOR,
                &format!("{label} native 3mf {n_name}")
            ),
            parse_stats(a_buf, ARES_GENERATOR, &format!("{label} ares 3mf {a_name}")),
            "{label} 3mf {a_name} differs at {case_dir:?}"
        );
    }
    let stats_pos = |names: &[String]| {
        names
            .iter()
            .position(|name| name == &format!("Metadata/plate_{}.statistics.json", plates[0]))
            .unwrap()
    };
    let rels_pos = |names: &[String]| {
        names
            .iter()
            .position(|name| name == "Metadata/_rels/model_settings.config.rels")
            .unwrap()
    };
    assert!(
        stats_pos(&a_names) < rels_pos(&a_names),
        "{label}: expected statistics before model_settings.config.rels in {a_names:?}"
    );
    assert!(
        stats_pos(&n_names) < rels_pos(&n_names),
        "{label}: native stats order sanity check"
    );
}

#[test]
fn export_statistics_on_sliced_export_3mf_matches_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = StatsFixtures::create("cli-ops-export-stats-3mf-");
    let settings = format!("{};{}", fx.machine.display(), fx.process.display());
    let filament = fx.filament.display().to_string();

    assert_stats_case(
        &runner,
        &fx,
        "saved-single",
        (
            &[
                "--export-statistics",
                "--slice",
                "0",
                "--export-3mf",
                "o.3mf",
                "--debug",
                "0",
                "--outputdir",
                "out",
            ],
            &[fx.e3.as_path()],
        ),
        &[1],
    );
    assert_stats_case(
        &runner,
        &fx,
        "saved-two-plates",
        (
            &[
                "--export-statistics",
                "--slice",
                "0",
                "--export-3mf",
                "o.3mf",
                "--debug",
                "0",
                "--outputdir",
                "out",
            ],
            &[fx.two_plates.as_path()],
        ),
        &[1, 2],
    );
    assert_stats_case(
        &runner,
        &fx,
        "stl-single",
        (
            &[
                "--export-statistics",
                "--slice",
                "1",
                "--export-3mf",
                "o.3mf",
                "--load-settings",
                &settings,
                "--load-filaments",
                &filament,
                "--debug",
                "0",
                "--outputdir",
                "out",
            ],
            &[fx.stl.as_path()],
        ),
        &[1],
    );
    assert_stats_case(
        &runner,
        &fx,
        "stl-multi-arranged",
        (
            &[
                "--export-statistics",
                "--slice",
                "0",
                "--export-3mf",
                "o.3mf",
                "--load-settings",
                &settings,
                "--load-filaments",
                &filament,
                "--debug",
                "0",
                "--outputdir",
                "out",
            ],
            &[fx.stl.as_path(), fx.ov.as_path()],
        ),
        &[1],
    );
}

#[test]
fn export_statistics_on_export_stl_matches_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = StatsFixtures::create("cli-ops-export-stats-stl-");

    for (label, input) in [
        ("stl-input", fx.stl.as_path()),
        ("saved-3mf-input", fx.e3.as_path()),
    ] {
        let args = ["--export-statistics", "--export-stl", "--outputdir", "out"];
        let native = observe_inputs(
            runner.bin(),
            (&fx.root, &fx.job),
            (label, "run", "native"),
            &args,
            &[input],
        );
        let ares = observe_inputs(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&fx.root, &fx.job),
            (label, "run", "ares"),
            &args,
            &[input],
        );
        assert_eq!(native, ares, "{label} at {:?}", fx.root);
        assert_eq!(native.rc, Some(0), "{label}");
    }
}
