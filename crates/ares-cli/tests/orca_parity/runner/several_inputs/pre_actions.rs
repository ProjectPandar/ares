//! Pre-action preset ordering for `--info --slice`, non-slice bed-reduction
//! diagnostics, and `--export-settings` on OBJ / mixed STL+OBJ inputs
//! (`OrcaSlicer.cpp:2280-3004,4414-4425,6326-6340`).
use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::first_3mf_open_errors::{Observation, observation, observe_inputs};
use crate::{orca_job_appdir, runner::OrcaRunner};

const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const OBJ: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.obj");
const S: &[u8] =
    include_bytes!("../../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const BB: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");

const MACHINE: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/machine-same-name.json"
);
const PROCESS_EXCL: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/process-compatible-excluding.json"
);
const PROCESS_INCL: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/process-compatible-including.json"
);
const FILAMENT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/validation/cli-exit/compat17/filament-generic-pla.json"
);

#[derive(Clone, Copy)]
enum PresetRegime {
    Incompatible,
    TwoFilaments,
    Valid,
}

struct Fixtures {
    root: PathBuf,
    job: PathBuf,
    stl: PathBuf,
    obj: PathBuf,
    saved: PathBuf,
    bbl: PathBuf,
    machine: PathBuf,
    process_excl: PathBuf,
    process_incl: PathBuf,
    filament: PathBuf,
}

impl Fixtures {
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
            obj: write("cube.obj", OBJ),
            saved: write("two-region-prism.3mf", S),
            bbl: write("two-object.3mf", BB),
            machine: write("machine.json", MACHINE),
            process_excl: write("process-excl.json", PROCESS_EXCL),
            process_incl: write("process-incl.json", PROCESS_INCL),
            filament: write("filament.json", FILAMENT),
            root,
        }
    }

    fn preset_args(&self, regime: PresetRegime) -> Vec<String> {
        let (process, filaments) = match regime {
            PresetRegime::Incompatible => (&self.process_excl, self.filament.display().to_string()),
            PresetRegime::TwoFilaments => (
                &self.process_incl,
                format!("{};{}", self.filament.display(), self.filament.display()),
            ),
            PresetRegime::Valid => (&self.process_incl, self.filament.display().to_string()),
        };
        vec![
            "--load-settings".into(),
            format!("{};{}", self.machine.display(), process.display()),
            "--load-filaments".into(),
            filaments,
            "--outputdir".into(),
            "out".into(),
        ]
    }

    fn compare(
        &self,
        runner: &OrcaRunner,
        (label, action): (&str, &[&str]),
        regime: PresetRegime,
        inputs: &[&Path],
    ) -> (Observation, Observation) {
        let mut owned: Vec<String> = action.iter().map(|s| (*s).to_owned()).collect();
        owned.extend(self.preset_args(regime));
        let args: Vec<&str> = owned.iter().map(String::as_str).collect();
        let native = observe_inputs(
            runner.bin(),
            (&self.root, &self.job),
            (label, "run", "native"),
            &args,
            inputs,
        );
        let ares = observe_inputs(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&self.root, &self.job),
            (label, "run", "ares"),
            &args,
            inputs,
        );
        assert_eq!(native, ares, "{label} at {:?}", self.root);
        (native, ares)
    }

    fn compare_with_default_log(
        &self,
        runner: &OrcaRunner,
        (label, action): (&str, &[&str]),
        regime: PresetRegime,
        inputs: &[&Path],
    ) -> (Observation, PathBuf) {
        let mut owned: Vec<String> = action.iter().map(|s| (*s).to_owned()).collect();
        owned.extend(self.preset_args(regime));
        let run_one = |bin: &Path, lane: &str| {
            let cwd = self.root.join("run").join(label).join(lane);
            fs::create_dir_all(cwd.join("out")).unwrap();
            let output = Command::new(bin)
                .current_dir(&cwd)
                .env("ORCA_JOB_APPDIR", &self.job)
                .env("ORCA_250_JOB_APPDIR", &self.job)
                .args(&owned)
                .args(inputs)
                .output()
                .unwrap();
            let input = inputs.first().copied().unwrap_or_else(|| Path::new(""));
            (observation(&cwd, (&self.root, input), &output), cwd)
        };
        let (native, native_cwd) = run_one(runner.bin(), "native");
        let (ares, _) = run_one(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
        assert_eq!(native, ares, "{label} at {:?}", self.root);
        (native, native_cwd)
    }
}

#[test]
fn info_before_slice_prints_stdout_after_preset_load() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = Fixtures::create("pre-info-slice-order-");
    let cases: &[(&str, PresetRegime, Vec<&Path>, i32)] = &[
        ("inc-stl", PresetRegime::Incompatible, vec![&fx.stl], 239),
        ("inc-obj", PresetRegime::Incompatible, vec![&fx.obj], 239),
        (
            "inc-s-stl",
            PresetRegime::Incompatible,
            vec![&fx.saved, &fx.stl],
            239,
        ),
        (
            "inc-bb-stl",
            PresetRegime::Incompatible,
            vec![&fx.bbl, &fx.stl],
            240,
        ),
        // 2.5.5 OrcaSlicer.cpp:3984-3987 pads filament_is_support, so --info prints before slicing.
        ("two-stl", PresetRegime::TwoFilaments, vec![&fx.stl], 0),
        ("two-obj", PresetRegime::TwoFilaments, vec![&fx.obj], 0),
    ];
    for (label, regime, inputs, expected_rc) in cases {
        let (native, _) = fx.compare(
            &runner,
            (label, &["--info", "--slice", "0"]),
            *regime,
            inputs,
        );
        assert_eq!(native.rc, Some(*expected_rc), "{label}");
        let expect_info = matches!(*regime, PresetRegime::TwoFilaments);
        assert_eq!(
            native.stdout.contains("number_of_facets"),
            expect_info,
            "{label}: info stdout {:?}",
            native.stdout
        );
    }
    // Slicing-stage failures (after preset setup passes) still emit --info first (`OrcaSlicer.cpp:6335`).
    for (label, regime, inputs, expected_rc) in [
        (
            "ok-s-stl",
            PresetRegime::Valid,
            [fx.saved.as_path(), fx.stl.as_path()],
            205,
        ),
        (
            "ok-bb-stl",
            PresetRegime::Valid,
            [fx.bbl.as_path(), fx.stl.as_path()],
            192,
        ),
    ] {
        let (native, _) = fx.compare(
            &runner,
            (label, &["--info", "--slice", "0"]),
            regime,
            &inputs,
        );
        assert_eq!(native.rc, Some(expected_rc), "{label}");
        assert!(
            native.stdout.contains("number_of_facets"),
            "{label}: expected info stdout before plate slice failure, got {:?}",
            native.stdout
        );
    }
}

#[test]
fn non_slice_actions_log_bed_reduction_on_shrunk_bbl_project() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = Fixtures::create("pre-bed-reduction-log-");
    let actions: &[(&str, &[&str])] = &[
        ("info", &["--info"]),
        ("inspect-mesh", &["--inspect-mesh"]),
        ("export-stl", &["--export-stl"]),
        ("export-settings", &["--export-settings", "out/o.json"]),
        ("info-export-stl", &["--info", "--export-stl"]),
    ];
    for (label, action) in actions {
        let (native, native_cwd) =
            fx.compare_with_default_log(&runner, (label, action), PresetRegime::Valid, &[&fx.bbl]);
        assert_eq!(native.rc, Some(0), "{label}");
        assert!(
            native.files.iter().any(|name| name == "00000.log"),
            "{label}: expected 00000.log in {:?}",
            native.files
        );
        let log = fs::read_to_string(native_cwd.join("00000.log")).unwrap();
        assert_eq!(
            log.matches(
                "old printable size {256, 256, 250} is larger than new printable size {220, 220, 250}"
            )
            .count(),
            1,
            "{label}: expected bed reduction diagnostic once in 00000.log, got {log:?}"
        );
    }
}

#[test]
fn export_settings_accepts_obj_and_mixed_stl_obj_inputs() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let fx = Fixtures::create("pre-export-settings-obj-");
    let cases: &[(&str, PresetRegime, Vec<&Path>, i32)] = &[
        ("inc-obj", PresetRegime::Incompatible, vec![&fx.obj], 239),
        (
            "inc-stl-obj",
            PresetRegime::Incompatible,
            vec![&fx.stl, &fx.obj],
            239,
        ),
        ("two-obj", PresetRegime::TwoFilaments, vec![&fx.obj], 0),
        (
            "two-stl-obj",
            PresetRegime::TwoFilaments,
            vec![&fx.stl, &fx.obj],
            0,
        ),
        ("ok-obj", PresetRegime::Valid, vec![&fx.obj], 0),
        ("ok-stl-obj", PresetRegime::Valid, vec![&fx.stl, &fx.obj], 0),
    ];
    for (label, regime, inputs, expected_rc) in cases {
        let (native, _) = fx.compare(
            &runner,
            (label, &["--export-settings", "out/o.json"]),
            *regime,
            inputs,
        );
        assert_eq!(native.rc, Some(*expected_rc), "{label}");
    }
}
