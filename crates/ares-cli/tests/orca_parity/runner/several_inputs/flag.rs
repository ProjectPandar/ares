//! `CLI::run` resets `is_bbl_3mf` before every positional input (`OrcaSlicer.cpp:1740`), so a
//! saved project followed by another model runs every later step as a non-BBL load.
use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use super::first_3mf_open_errors::observation;
use crate::{
    case_support::{cli_no_check, cli_non_bbl_3mf::without_generator_tags},
    runner::OrcaRunner,
};

const BAMBU: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const ENDER: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/non-bbl.3mf");
const PRISM: &[u8] =
    include_bytes!("../../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/validation/print-bed-two-plates.3mf");
const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const TALL: &[u8] = include_bytes!("../../../../../../tests/parity/overhang.stl");
const EMPTY: &[u8] =
    include_bytes!("../../../../../../tests/parity/export-stl-saved-project/saved-empty.3mf");
const OBJ: &[u8] = include_bytes!("../../../../../../tests/parity/export-stl-direct/cube.obj");

pub(super) type File<'a> = (&'a str, &'a [u8]);

/// Rewrites the embedded settings and the `OrcaSlicer` version of a saved project.
pub(super) fn edited(
    source: &[u8],
    version: Option<&str>,
    edit: impl Fn(&mut serde_json::Map<String, serde_json::Value>),
) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map = serde_json::from_slice(&data).unwrap();
            edit(&mut map);
            data = serde_json::to_vec(&map).unwrap();
        }
        if let Some(version) = version.filter(|_| name == "3D/3dmodel.model") {
            let text = String::from_utf8(data).unwrap();
            let current = "<metadata name=\"OrcaSlicer\">2.4.2<";
            assert!(text.contains(current));
            data = text
                .replace(
                    current,
                    &format!("<metadata name=\"OrcaSlicer\">{version}<"),
                )
                .into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

/// Runs each case in both programs and compares every observed output.
pub(super) fn compare(cases: &[(&str, &[File<'_>], &[&str])]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    for (name, files, extra) in cases {
        let root = tempfile::Builder::new()
            .prefix("several-inputs-flag-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let inputs = root.join("in");
        fs::create_dir(&inputs).unwrap();
        let paths: Vec<PathBuf> = files
            .iter()
            .map(|(name, bytes)| {
                let path = inputs.join(name);
                fs::write(&path, bytes).unwrap();
                path
            })
            .collect();
        let mut args: Vec<OsString> = ["--debug", "0", "--outputdir", "out"]
            .iter()
            .chain(*extra)
            .map(Into::into)
            .collect();
        args.extend(paths.iter().map(Into::into));
        // Native may abort while it removes the backup folder of merged models.
        let [native, ares] = [
            (runner.bin().as_path(), "native"),
            (Path::new(env!("CARGO_BIN_EXE_ares")), "ares"),
        ]
        .map(|(bin, engine)| {
            let output = cli_no_check::run(bin, &root, engine, &args);
            observation(&root.join(engine).join("cwd"), (&root, &paths[0]), &output)
        });
        assert_eq!(native, ares, "case {name} at {}", root.display());
    }
}

const SETTINGS: [&str; 2] = ["--export-settings", "out/o.json"];
const SETTINGS_UPTODATE: [&str; 3] = ["--export-settings", "out/o.json", "--uptodate"];

#[test]
fn later_input_keeps_machine_and_process_defaults_in_exported_settings() {
    let plain = without_generator_tags(ENDER);
    compare(&[
        ("bambu", &[("b.3mf", BAMBU), ("a.stl", STL)], &SETTINGS),
        (
            "bambu arrange 0",
            &[("b.3mf", BAMBU), ("a.stl", STL)],
            &["--export-settings", "out/o.json", "--arrange", "0"],
        ),
        (
            "bambu then a plain project",
            &[("b.3mf", BAMBU), ("p.3mf", &plain)],
            &SETTINGS,
        ),
        (
            "bambu then another Bambu project",
            &[("b.3mf", BAMBU), ("t.3mf", TWO_PLATES)],
            &SETTINGS,
        ),
    ]);
}

#[test]
fn later_input_keeps_the_system_values_beside_loaded_filaments() {
    let filament = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility/filament.json");
    let filament = filament.to_str().unwrap();
    let load = [
        "--export-settings",
        "out/o.json",
        "--load-filaments",
        filament,
    ];
    compare(&[
        ("one input", &[("b.3mf", BAMBU)], &load),
        ("later model", &[("b.3mf", BAMBU), ("a.stl", STL)], &load),
    ]);
}

#[test]
fn later_input_refreshes_uptodate_settings_from_system_presets() {
    let listed = edited(PRISM, None, |settings| {
        settings.insert(
            "different_settings_to_system".to_owned(),
            serde_json::json!([
                "brim_width;compatible_printers;wall_loops;wall_generator",
                "",
                "",
                "retraction_length"
            ]),
        );
    });
    let stale_index = edited(PRISM, None, |settings| {
        settings.insert(
            "filament_self_index".to_owned(),
            serde_json::json!(["1", "3"]),
        );
    });
    compare(&[
        (
            "bambu",
            &[("b.3mf", BAMBU), ("a.stl", STL)],
            &SETTINGS_UPTODATE,
        ),
        (
            "prism",
            &[("p.3mf", PRISM), ("a.stl", STL)],
            &SETTINGS_UPTODATE,
        ),
        (
            "listed changes",
            &[("p.3mf", &listed), ("a.stl", STL)],
            &SETTINGS_UPTODATE,
        ),
        (
            "stale filament index",
            &[("p.3mf", &stale_index), ("a.stl", STL)],
            &SETTINGS_UPTODATE,
        ),
        (
            "refresh files stay unread",
            &[("b.3mf", BAMBU), ("a.stl", STL)],
            &[
                "--export-settings",
                "out/o.json",
                "--uptodate",
                "--uptodate-settings",
                "missing.json",
                "--uptodate-filaments",
                "missing.json",
            ],
        ),
    ]);
}

#[test]
fn later_input_refreshes_uptodate_slices_from_system_presets() {
    let slice = ["--slice", "0", "--uptodate"];
    compare(&[
        ("bambu", &[("b.3mf", BAMBU), ("a.stl", STL)], &slice),
        ("prism", &[("p.3mf", PRISM), ("a.stl", STL)], &slice),
        ("ender", &[("e.3mf", ENDER), ("a.stl", STL)], &slice),
    ]);
}

#[test]
fn plain_project_keeps_its_object_ids_and_adds_no_preset_defaults() {
    let plain = without_generator_tags(ENDER);
    let slice = ["--slice", "0"];
    compare(&[
        ("second", &[("b.3mf", BAMBU), ("p.3mf", &plain)], &slice),
        ("first", &[("p.3mf", &plain), ("a.stl", STL)], &slice),
    ]);
}

#[test]
fn later_input_keeps_wrapping_detection_of_an_old_project() {
    let old = edited(BAMBU, Some("2.1.0"), |settings| {
        settings.insert("enable_wrapping_detection".to_owned(), "1".into());
    });
    compare(&[
        ("settings", &[("b.3mf", &old), ("a.stl", STL)], &SETTINGS),
        ("settings alone", &[("b.3mf", &old)], &SETTINGS),
        (
            "slice",
            &[("b.3mf", &old), ("a.stl", STL)],
            &["--slice", "0"],
        ),
    ]);
}

#[test]
fn fresh_models_keep_the_changes_a_process_file_lists() {
    let presets = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/direct-stl-process-compatibility");
    let mut process: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&fs::read(presets.join("process.json")).unwrap()).unwrap();
    process.insert(
        "different_settings_to_system".to_owned(),
        serde_json::json!(["brim_width;bridge_speed", "", ""]),
    );
    let folder = tempfile::tempdir_in(crate::artifacts::root_from_env().unwrap()).unwrap();
    let listed = folder.path().join("process.json");
    fs::write(&listed, serde_json::to_vec(&process).unwrap()).unwrap();
    let machine = presets.join("machine.json");
    let settings = format!("{};{}", machine.display(), listed.display());
    let filament = presets.join("filament.json").display().to_string();
    let load = ["--load-settings", &settings, "--load-filaments", &filament];
    compare(&[
        (
            "slice",
            &[("a.stl", STL), ("b.stl", TALL)],
            &[&["--slice", "0"][..], &load].concat(),
        ),
        (
            "settings",
            &[("a.stl", STL)],
            &[&SETTINGS[..], &load].concat(),
        ),
    ]);
}

#[test]
fn later_input_arranges_exported_stl_objects() {
    let upward = edited(BAMBU, None, |settings| {
        settings.insert(
            "upward_compatible_machine".to_owned(),
            serde_json::json!(["Bambu Lab A1 0.4 nozzle"]),
        );
    });
    let plain = without_generator_tags(ENDER);
    let bambu: &[File<'_>] = &[("b.3mf", BAMBU), ("a.stl", STL)];
    compare(&[
        ("bambu", bambu, &["--export-stl"]),
        ("bambu folder", bambu, &["--export-stls", "out/parts"]),
        (
            "prism raw",
            &[("p.3mf", PRISM), ("a.stl", STL)],
            &["--export-stl", "--arrange", "0"],
        ),
        (
            "archive upward list",
            &[("b.3mf", &upward), ("a.stl", STL)],
            &["--export-stl"],
        ),
        (
            "prism",
            &[("p.3mf", PRISM), ("a.stl", TALL), ("c.obj", OBJ)],
            &["--export-stl"],
        ),
        (
            "two plates",
            &[("t.3mf", TWO_PLATES), ("a.stl", STL)],
            &["--export-stl"],
        ),
        (
            "bambu then a plain project",
            &[("b.3mf", BAMBU), ("p.3mf", &plain)],
            &["--export-stl"],
        ),
        (
            "bambu with settings",
            &[("b.3mf", BAMBU), ("a.stl", TALL)],
            &["--export-stl", "--export-settings", "out/o.json"],
        ),
    ]);
}

#[test]
fn info_lists_several_models_in_arranged_order() {
    let mixed: &[File<'_>] = &[("a.stl", STL), ("b.stl", TALL), ("c.obj", OBJ)];
    compare(&[
        ("mixed", mixed, &["--info"]),
        ("mixed raw", mixed, &["--info", "--arrange", "0"]),
        ("bambu alone", &[("b.3mf", BAMBU)], &["--info"]),
        ("bambu", &[("b.3mf", BAMBU), ("a.stl", STL)], &["--info"]),
        (
            "ender",
            &[("e.3mf", ENDER), ("b.stl", TALL), ("a.stl", STL)],
            &["--info"],
        ),
    ]);
}

#[test]
fn info_leaves_the_other_actions_unchanged() {
    let settings: &[&str] = &["--info", "--export-settings", "out/o.json"];
    let slice: &[&str] = &["--info", "--slice", "0"];
    compare(&[
        ("settings", &[("b.3mf", BAMBU), ("a.stl", STL)], settings),
        ("saved first", &[("b.3mf", BAMBU), ("a.stl", STL)], slice),
        (
            "fresh models",
            &[("a.stl", STL), ("b.stl", TALL), ("c.obj", OBJ)],
            slice,
        ),
    ]);
}

#[test]
fn inspection_merges_loaded_filaments_into_the_saved_project() {
    let compat = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/validation/cli-exit/compat17");
    let machine = compat.join("machine-same-name.json");
    let process = compat.join("process-compatible-including.json");
    let filament = compat.join("filament-generic-pla.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let filaments = format!("{0};{0}", filament.display());
    let load = ["--load-settings", &settings, "--load-filaments", &filaments];
    let files: &[File<'_>] = &[("p.3mf", PRISM), ("a.stl", STL)];
    let info = [&["--info"][..], &load].concat();
    let mesh = [&["--inspect-mesh"][..], &load].concat();
    compare(&[
        ("info", files, &info),
        ("mesh", files, &mesh),
        ("mesh alone", &files[..1], &mesh),
    ]);
}

#[test]
fn empty_saved_project_is_refused_before_its_version_check() {
    let files: &[File<'_>] = &[("e.3mf", EMPTY), ("a.stl", STL)];
    compare(&[
        ("newer", files, &["--info"]),
        ("alone", &files[..1], &["--info", "--allow-newer-file"]),
        ("stl", files, &["--export-stl", "--allow-newer-file"]),
        (
            "settings",
            files,
            &[&SETTINGS[..], &["--allow-newer-file"]].concat(),
        ),
    ]);
}
