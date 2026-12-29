#![cfg(target_os = "linux")]
//! `OrcaSlicer.cpp:3850-3923`: `--filament-colour` replaces the colours of a saved
//! project entry by entry, whatever the length of the list.

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{
    cli_no_check::{gcode, inventory, run},
    export_3mf::{archive_members, compare_archive_members},
    export_3mf_sliced_rejection::rewrite_project,
};
use crate::{
    artifacts,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root, seeded_reference_enabled},
};

const ONE: &str = "h2c-startup-hotend.3mf";
const SHARED_EXTRUDER: &str = "template-rng/raise3d-dual.3mf";
const TWO: &str = "bbl-type1-tower/h2c-0.6-two-heads.3mf";
const THREE: &str = "by-object-filament-header/ordinary-by-layer-tower.3mf";
/// The stock H2C script leaves the X that skip points start from unset
/// (`GCode.cpp:1226,1514-1538`).
const TWO_ARGS: [&str; 1] = ["--prime-tower-skip-points=0"];

const SLICE: &[&str] = &["--slice", "1"];
const EXPORT_3MF: &[&str] = &["--export-3mf", "saved.3mf"];
const EXPORT_SETTINGS: &[&str] = &["--export-settings", "out/settings.json"];

#[test]
fn colours_past_the_only_filament_are_dropped() {
    for colours in ["#FF0000;#00FF00", "#FF0000;#00FF00;#0000FF"] {
        for action in [SLICE, EXPORT_3MF, EXPORT_SETTINGS] {
            matches_native(&fixture(ONE), action, colours, &[]);
        }
    }
}

#[test]
fn colours_past_the_only_filament_of_two_extruders_are_dropped() {
    for colours in ["#FF0000;#00FF00", "#FF0000;#00FF00;#0000FF"] {
        matches_native(&fixture(SHARED_EXTRUDER), EXPORT_3MF, colours, &[]);
    }
}

/// The machine script draws random numbers.
#[test]
fn seeded_slice_drops_colours_past_the_only_filament_of_two_extruders() {
    if !seeded_reference_enabled() {
        return;
    }
    for colours in ["#FF0000;#00FF00", "#FF0000;#00FF00;#0000FF"] {
        matches_native(&fixture(SHARED_EXTRUDER), SLICE, colours, &[]);
    }
}

#[test]
fn colours_past_the_second_filament_are_dropped() {
    for action in [SLICE, EXPORT_3MF] {
        matches_native(&fixture(TWO), action, "#FF0000;#00FF00;#0000FF", &TWO_ARGS);
    }
}

#[test]
fn filaments_past_the_list_keep_their_colour() {
    for action in [SLICE, EXPORT_3MF] {
        matches_native(&fixture(TWO), action, "#FF0000", &TWO_ARGS);
    }
}

#[test]
fn empty_entry_keeps_the_saved_colour() {
    for action in [SLICE, EXPORT_3MF] {
        matches_native(&fixture(THREE), action, "#FF0000;;#0000FF", &[]);
    }
}

#[test]
fn colours_fill_a_missing_palette() {
    let input = without_palette(&fixture(TWO));
    for colours in ["#FF0000", ";#00FF00"] {
        for action in [SLICE, EXPORT_3MF] {
            matches_native(&input, action, colours, &TWO_ARGS);
        }
    }
}

#[test]
fn saved_colours_match_native() {
    for action in [SLICE, EXPORT_3MF] {
        matches_native(&fixture(THREE), action, "#F2754E;#207F9F;#7744CC", &[]);
    }
}

#[test]
fn colours_apply_to_loaded_filaments() {
    let filament = repo_root().join("tests/parity/cli-saved-project-family/petg.json");
    let filaments = [filament.to_str().unwrap(); 3].join(";");
    let load = ["--load-filaments", &filaments];
    for colours in ["#FF0000;;#0000FF", "#FF0000"] {
        for action in [SLICE, EXPORT_3MF] {
            matches_native(&fixture(THREE), action, colours, &load);
        }
    }
}

fn fixture(name: &str) -> Vec<u8> {
    fs::read(repo_root().join("tests/parity").join(name)).unwrap()
}

fn without_palette(input: &[u8]) -> Vec<u8> {
    rewrite_project(input, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config
            .as_object_mut()
            .unwrap()
            .remove("filament_colour")
            .unwrap();
        config.to_string()
    })
}

fn matches_native(input: &[u8], action: &[&str], colours: &str, extra: &[&str]) {
    matches_native_with(input, action, Some(colours), extra);
}

fn matches_native_with(input: &[u8], action: &[&str], colours: Option<&str>, extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("filament-colour-list-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("input.3mf");
    fs::write(&project, input).unwrap();
    let mut argv: Vec<OsString> = ["--debug", "0", "--outputdir", "out"]
        .iter()
        .chain(action)
        .map(OsString::from)
        .collect();
    if let Some(colours) = colours {
        argv.extend(["--filament-colour".into(), colours.into()]);
    }
    argv.extend(extra.iter().map(OsString::from));
    argv.push(project.into_os_string());
    fs::write(root.join("argv"), format!("{argv:?}\n")).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let context = format!("{action:?} {colours:?}: {root:?}");
    assert_eq!(native.status.code(), Some(0), "{context}");
    assert_eq!(ares, native, "{context}");
    let [native, ares] = ["native", "ares"].map(|engine| root.join(engine).join("cwd"));
    assert_eq!(inventory(&ares), inventory(&native), "{context}");
    let [actual, expected] = [&ares, &native]
        .map(|cwd| result_comparison_bytes(&fs::read(cwd.join("out/result.json")).unwrap()));
    assert_eq!(actual, expected, "{context}");
    match action[0] {
        "--slice" => assert!(gcode(&ares) == gcode(&native), "G-code differs: {context}"),
        "--export-3mf" => {
            let path = ares.join("out/saved.3mf");
            compare_archive_members(
                &archive_members(&native.join("out/saved.3mf")),
                &archive_members(&path),
                &path,
            );
        }
        _ => assert!(
            fs::read(ares.join("out/settings.json")).unwrap()
                == fs::read(native.join("out/settings.json")).unwrap(),
            "settings differ: {context}"
        ),
    }
}

#[test]
fn short_filament_vectors_are_padded_only_by_the_rebuild_trigger() {
    for key in ["filament_is_support", "filament_diameter"] {
        let input = rewrite_project(&fixture(TWO), |name, text| {
            if name != "Metadata/project_settings.config" {
                return text.to_owned();
            }
            let mut config: Value = serde_json::from_str(text).unwrap();
            let values = config[key].as_array().unwrap();
            config[key] = Value::Array(values[..1].to_vec());
            config.to_string()
        });
        for action in [SLICE, EXPORT_3MF, EXPORT_SETTINGS] {
            matches_native_with(&input, action, None, &TWO_ARGS);
            matches_native(&input, action, "#FF0000;#00FF00", &TWO_ARGS);
        }
    }
}
