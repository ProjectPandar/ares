//! Dual-lane parity coverage for `--datadir`, `--load-defaultfila`, and
//! standalone `--export-slicedata` (`OrcaSlicer.cpp:1172,1399,1585-1587,2318-2332,6433-6441,8237`).
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::first_3mf_open_errors::{Observation, observe_inputs};
use crate::{orca_job_appdir, runner::OrcaRunner};

const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const OV: &[u8] = include_bytes!("../../../../../../tests/parity/overhang.stl");
const E3: &[u8] = include_bytes!("../../../../../../tests/parity/orca_cli_ender3.3mf");
const BB: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const MACHINE: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/machine-same-name.json"
);
const PROCESS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/process-compatible-including.json"
);
const FILAMENT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/filament-generic-pla.json"
);

struct OpsFixtures {
    root: PathBuf,
    job: PathBuf,
    stl: PathBuf,
    ov: PathBuf,
    e3: PathBuf,
    bbl: PathBuf,
    machine: PathBuf,
    process: PathBuf,
    filament: PathBuf,
}

impl OpsFixtures {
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
            bbl: write("two-object.3mf", BB),
            machine: write("machine.json", MACHINE),
            process: write("process.json", PROCESS),
            filament: write("filament.json", FILAMENT),
            root,
        }
    }

    fn compare(
        &self,
        runner: &OrcaRunner,
        label: &str,
        args: &[&str],
        inputs: &[&Path],
    ) -> Observation {
        let native = observe_inputs(
            runner.bin(),
            (&self.root, &self.job),
            (label, "run", "native"),
            args,
            inputs,
        );
        let ares = observe_inputs(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&self.root, &self.job),
            (label, "run", "ares"),
            args,
            inputs,
        );
        assert_eq!(native, ares, "{label} at {:?}", self.root);
        native
    }
}

#[test]
fn datadir_admitted_on_direct_stl_slice1_and_multi_stl() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = OpsFixtures::create("cli-ops-datadir-");
    let settings = format!("{};{}", fx.machine.display(), fx.process.display());
    let filament = fx.filament.display().to_string();
    let dd = fx.root.join("datadir");
    fs::create_dir(&dd).unwrap();
    let dd_str = dd.display().to_string();

    for (label, slice_arg, inputs) in [
        ("stl-slice1", "1", vec![fx.stl.as_path()]),
        (
            "multi-stl-slice0",
            "0",
            vec![fx.stl.as_path(), fx.ov.as_path()],
        ),
    ] {
        let args = [
            "--datadir",
            &dd_str,
            "--slice",
            slice_arg,
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "--outputdir",
            "out",
        ];
        let native = fx.compare(&runner, label, &args, &inputs);
        assert_eq!(native.rc, Some(0), "{label}");
    }
}

#[test]
fn load_defaultfila_applies_across_export_settings_export_stl_and_info() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = OpsFixtures::create("cli-ops-defaultfila-");
    let settings = format!("{};{}", fx.machine.display(), fx.process.display());
    let trailing = format!("{};", fx.filament.display());
    let leading = format!(";{}", fx.filament.display());

    let cases: &[(&str, &[&str], &str)] = &[
        (
            "es-trailing",
            &["--export-settings", "out/o.json"],
            &trailing,
        ),
        ("es-leading", &["--export-settings", "out/o.json"], &leading),
        ("export-stl-trailing", &["--export-stl"], &trailing),
        ("info-trailing", &["--info"], &trailing),
        ("inspect-mesh-trailing", &["--inspect-mesh"], &trailing),
    ];
    for (label, action, filaments) in cases {
        let mut args = vec![
            "--load-defaultfila",
            "--load-settings",
            &settings,
            "--load-filaments",
            filaments,
        ];
        args.extend_from_slice(action);
        args.extend_from_slice(&["--outputdir", "out"]);
        let native = fx.compare(&runner, label, &args, &[fx.bbl.as_path()]);
        assert_eq!(native.rc, Some(0), "{label}");
    }
}

#[test]
fn standalone_export_slicedata_without_slice_matches_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = OpsFixtures::create("cli-ops-slicedata-only-");

    for (label, input) in [
        ("saved-3mf", fx.e3.as_path()),
        ("direct-stl", fx.stl.as_path()),
    ] {
        let args = ["--export-slicedata", "out/sd", "--outputdir", "out"];
        let native = fx.compare(&runner, label, &args, &[input]);
        assert_eq!(native.rc, Some(0), "{label}");
    }

    let conflict = [
        "--export-slicedata",
        "out/sd",
        "--load-slicedata",
        "out/sd",
        "--outputdir",
        "out",
    ];
    let native = fx.compare(&runner, "conflict-3mf", &conflict, &[fx.e3.as_path()]);
    assert_eq!(native.rc, Some(254));
}
