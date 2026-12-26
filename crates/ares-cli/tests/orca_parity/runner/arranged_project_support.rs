#![cfg(target_os = "linux")]

//! Two-cube project fixtures and plate comparisons for CLI arrangement parity tests.

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Map, Value};

use super::{OrcaRunner, profile_entry::plater_archive::rewrite_archive};
use crate::{case_support::cli_run as run, golden, native_wall_clock::result_comparison_bytes};

pub(super) const CUBE: &str = "tests/parity/two-loaded-filament-arrange/cube10.stl";

pub(super) fn work_dir(prefix: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

/// Two cubes, each on its own filament, from the Neptune (`non-bbl`) project.
pub(super) struct TwoCubes {
    /// Written by an application that is neither OrcaSlicer nor Bambu Studio.
    pub(super) plain: bool,
}

impl TwoCubes {
    pub(super) fn write(&self, path: &Path) {
        let source = super::repo_root()
            .join("tests/parity/bbl-layer-object-labels")
            .join("non-bbl.3mf");
        let project = rewrite_archive(&fs::read(source).unwrap(), |name, text| match name {
            "3D/3dmodel.model" if self.plain => Some(
                text.lines()
                    .filter(|line| {
                        ["Application", "OrcaSlicer", "BambuStudio:3mfVersion"]
                            .iter()
                            .all(|key| !line.contains(&format!(r#"<metadata name="{key}">"#)))
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            _ => None,
        });
        fs::write(path, project).unwrap();
    }
}

/// `--load-settings` and `--load-filaments` for two Centauri Carbon filaments, with `overrides`
/// written into the process preset.
pub(super) fn loaded_presets(root: &Path, overrides: &Value) -> [String; 2] {
    let repo = super::repo_root();
    let fixture = repo.join("tests/parity/stl-loaded-filament-ids-tower");
    let mut process: Map<String, Value> =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process.extend(overrides.as_object().unwrap().clone());
    let path = root.join("process.json");
    fs::write(&path, serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    let machine = repo.join(
        "OrcaSlicer/resources/profiles/Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json",
    );
    let filament = |name: &str| fixture.join(name).display().to_string();
    [
        format!("{};{}", machine.display(), path.display()),
        format!(
            "{};{}",
            filament("filament_1.json"),
            filament("filament_2.json")
        ),
    ]
}

pub(super) fn argv(args: &[&str], inputs: &[&Path]) -> Vec<OsString> {
    ["--outputdir", "out"]
        .into_iter()
        .chain(args.iter().copied())
        .map(OsString::from)
        .chain(inputs.iter().map(|path| path.as_os_str().to_owned()))
        .collect()
}

/// Runs both programs, which must exit with `status`, and compares stderr, the report, and the
/// G-code of every plate.
pub(super) fn compare_plates(root: &Path, argv: &[OsString], runner: &OrcaRunner, status: i32) {
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    for (label, output) in [("Native", &native), ("Ares", &ares)] {
        assert_eq!(
            output.status.code(),
            Some(status),
            "{label} exit at {root:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let [(native_report, native_plates), (ares_report, ares_plates)] =
        ["native", "ares"].map(|label| {
            let out = root.join(label).join("cwd/out");
            let report = result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
            let mut plates: Vec<_> = fs::read_dir(&out)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| path.extension().is_some_and(|name| name == "gcode"))
                .collect();
            plates.sort();
            (report, plates)
        });
    assert_eq!(ares_report, native_report, "report differs at {root:?}");
    assert_eq!(native_plates.is_empty(), status != 0, "{native_plates:?}");
    assert_eq!(ares_plates.len(), native_plates.len(), "plates at {root:?}");
    for (native, ares) in native_plates.iter().zip(&ares_plates) {
        assert_eq!(ares.file_name(), native.file_name());
        golden::compare_ordered_bytes_generator_only(
            &fs::read(native).unwrap(),
            &fs::read(ares).unwrap(),
        )
        .unwrap_or_else(|difference| panic!("{ares:?} differs: {difference}"));
    }
}
