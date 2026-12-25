//! Two-cube project fixtures and export comparisons for the CLI arrangement tests.

use std::{ffi::OsString, fs, io::Read, path::Path};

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

/// Two cubes, each on its own filament, from the Neptune (`non-bbl`) or X1C (`two-object`) project.
pub(super) struct TwoCubes<'a> {
    pub(super) source: &'a str,
    /// Written by an application that is neither OrcaSlicer nor Bambu Studio.
    pub(super) plain: bool,
    pub(super) one_filament: bool,
    pub(super) settings: Value,
    /// Moves the second cube of the X1C project onto a second plate.
    pub(super) two_plates: bool,
}

impl TwoCubes<'_> {
    pub(super) fn write(&self, path: &Path) {
        let source = super::repo_root()
            .join("tests/parity/bbl-layer-object-labels")
            .join(self.source);
        let project = rewrite_archive(&fs::read(source).unwrap(), |name, text| match name {
            "Metadata/project_settings.config" => {
                let mut settings: Map<String, Value> = serde_json::from_str(text).unwrap();
                settings.extend(self.settings.as_object().unwrap().clone());
                Some(serde_json::to_string(&settings).unwrap())
            }
            "Metadata/model_settings.config" => Some(self.model_settings(text)),
            "3D/3dmodel.model" => Some(self.model(text)),
            _ => None,
        });
        fs::write(path, project).unwrap();
    }

    fn model(&self, text: &str) -> String {
        let mut model = text.to_owned();
        if self.plain {
            model = text
                .lines()
                .filter(|line| {
                    ["Application", "OrcaSlicer", "BambuStudio:3mfVersion"]
                        .iter()
                        .all(|name| !line.contains(&format!(r#"<metadata name="{name}">"#)))
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        if self.two_plates {
            assert_eq!(model.matches("128 122 5").count(), 1);
            // The plates of a 256 mm bed are 307.2 mm apart.
            model = model.replace("128 122 5", "435.2 122 5");
        }
        model
    }

    fn model_settings(&self, text: &str) -> String {
        let mut settings = text.to_owned();
        if self.one_filament {
            settings =
                settings.replace(r#"key="extruder" value="2""#, r#"key="extruder" value="1""#);
        }
        if self.two_plates {
            let start = settings.rfind("    <model_instance>").unwrap();
            let end = settings.find("  </plate>").unwrap();
            let moved = settings[start..end].to_owned();
            settings.replace_range(
                start..end,
                &format!(
                    "  </plate>\n  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n{moved}"
                ),
            );
        }
        settings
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
        .iter()
        .chain(args)
        .map(OsString::from)
        .chain(inputs.iter().map(|input| input.as_os_str().to_owned()))
        .collect()
}

/// Runs both programs, which must succeed with the same report, and returns `read` of both outputs.
fn exports<T>(
    root: &Path,
    argv: &[OsString],
    runner: &OrcaRunner,
    read: impl Fn(&Path) -> T,
) -> [T; 2] {
    let outputs = [
        ("native", runner.bin().clone()),
        ("ares", env!("CARGO_BIN_EXE_ares").into()),
    ]
    .map(|(label, bin)| {
        let output = run(&bin, root, label, argv);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{label} exit at {root:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let out = root.join(label).join("cwd/out");
        let report = result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
        (read(&out), report)
    });
    let [(native, native_report), (ares, ares_report)] = outputs;
    assert_eq!(ares_report, native_report, "report differs at {root:?}");
    [native, ares]
}

/// Runs both programs, which must exit with `status`, and compares the messages, the report and the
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

/// The build items' transforms and the tower positions of the exported project.
pub(super) fn compare_export_3mf(root: &Path, argv: &[OsString], runner: &OrcaRunner) {
    let [native, ares] = exports(root, argv, runner, |out| {
        let bytes = fs::read(out.join("arranged.3mf")).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut entry = |name: &str| {
            let mut text = String::new();
            archive
                .by_name(name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            text
        };
        let transforms: Vec<String> = entry("3D/3dmodel.model")
            .lines()
            .filter(|line| line.contains("<item "))
            .map(|line| {
                let (_, transform) = line.split_once("transform=\"").unwrap();
                transform.split('"').next().unwrap().to_owned()
            })
            .collect();
        assert_eq!(transforms.len(), 2, "{out:?}");
        let settings: Value =
            serde_json::from_str(&entry("Metadata/project_settings.config")).unwrap();
        let tower = ["wipe_tower_x", "wipe_tower_y"].map(|key| settings[key].clone());
        (transforms, tower)
    });
    assert_eq!(ares, native, "exported placement differs at {root:?}");
}

pub(super) fn compare_export_stl(root: &Path, argv: &[OsString], runner: &OrcaRunner) {
    let [native, ares] = exports(root, argv, runner, |out| {
        let mut files: Vec<_> = fs::read_dir(out.join("stl"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|path| {
                let name = path.file_name().unwrap().to_owned();
                (name, fs::read(path).unwrap())
            })
            .collect();
        files.sort();
        assert_eq!(files.len(), 2, "{out:?}");
        files
    });
    assert!(ares == native, "exported STL differs at {root:?}");
}
