#![cfg(target_os = "linux")]

//! Options typed on the command line win over everything the CLI changes in the loaded config
//! before a plate is sliced (`OrcaSlicer.cpp:6924-6926`).

use std::{fs, path::PathBuf};

use super::{
    OrcaRunner, profile_entry::plater_archive::rewrite_archive, repo_root,
    sweep_cli_support::compare_cli,
};
use crate::golden;

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");

/// The saved two-colour project, with its prime tower switched on or off.
fn project(tower: bool) -> Vec<u8> {
    rewrite_archive(PROJECT, |name, text| {
        (name == "Metadata/project_settings.config").then(|| {
            let mut config: serde_json::Value = serde_json::from_str(text).unwrap();
            config["enable_prime_tower"] = if tower { "1" } else { "0" }.into();
            config.to_string()
        })
    })
}

/// `project` with the second object on a plate of its own.
fn on_two_plates(project: &[u8]) -> Vec<u8> {
    rewrite_archive(project, |name, text| match name {
        "3D/3dmodel.model" => {
            assert_eq!(text.matches("128 122 5").count(), 1);
            Some(text.replace("128 122 5", "435.2 122 5"))
        }
        "Metadata/model_settings.config" => {
            let second = text.rfind("    <model_instance>").unwrap();
            Some(format!(
                "{}  </plate>\n  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    \
                 <metadata key=\"plater_name\" value=\"\"/>\n    \
                 <metadata key=\"locked\" value=\"false\"/>\n{}",
                &text[..second],
                &text[second..]
            ))
        }
        _ => None,
    })
}

/// Slices `project` (or two STL cubes) with one filament preset loaded for both slots, and
/// compares the report and the G-code of every plate with Native.
fn slice(name: &str, project: Option<Vec<u8>>, plates: usize, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(name)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let preset = |name: &str| profiles.join(name).to_str().unwrap().to_owned();
    let filament = preset("filament/Bambu PLA Basic @BBL X1C.json");
    let models: Vec<PathBuf> = match project {
        Some(project) => {
            let path = root.join("project.3mf");
            fs::write(&path, project).unwrap();
            vec![path]
        }
        None => vec![repo_root().join("tests/parity/cube10.stl"); 2],
    };
    let argv: Vec<_> = [
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            preset("machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
            preset("process/0.20mm Standard @BBL X1C.json")
        ),
        "--load-filaments".to_owned(),
        format!("{filament};{filament}"),
    ]
    .into_iter()
    .chain(flags.iter().map(|&flag| flag.to_owned()))
    .map(Into::into)
    .chain(models.into_iter().map(PathBuf::into_os_string))
    .collect();
    compare_cli(&root, &argv, &runner);
    for plate in 1..=plates {
        let gcode = |side: &str| {
            let path = root.join(format!("{side}/cwd/out/plate_{plate}.gcode"));
            fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
        };
        golden::compare_ordered_bytes_generator_only(&gcode("native"), &gcode("ares"))
            .unwrap_or_else(|difference| panic!("plate {plate} differs at {root:?}: {difference}"));
    }
}

/// One preset for all filaments switches the tower off (`:4316-4343`), the option switches it on.
#[test]
fn typed_prime_tower_is_printed_with_one_filament_preset() {
    let flags = ["--arrange=0", "--enable-prime-tower=1"];
    slice("typed-tower-on-", Some(project(false)), 1, &flags);
}

#[test]
fn typed_prime_tower_is_printed_on_every_plate() {
    let flags = [
        "--arrange=0",
        "--enable-prime-tower=1",
        "--outer-wall-filament-id=1",
        "--sparse-infill-filament-id=2",
    ];
    let project = on_two_plates(&project(false));
    slice("typed-tower-two-plates-", Some(project), 2, &flags);
}

#[test]
fn typed_prime_tower_off_wins_over_the_saved_tower() {
    let flags = ["--arrange=0", "--enable-prime-tower=0"];
    slice("typed-tower-off-", Some(project(true)), 1, &flags);
}

/// Nothing changes the wall count after the options are applied the first time.
#[test]
fn typed_option_without_a_later_change_is_kept() {
    let flags = ["--arrange=0", "--wall-loops=4"];
    slice("typed-wall-loops-", Some(project(false)), 1, &flags);
}

/// The list replaces the values already spread over the filament variants (`:4256-4259`).
#[test]
fn typed_filament_list_replaces_the_variant_values() {
    let flags = ["--arrange=0", "--nozzle-temperature=231,232"];
    slice("typed-temperatures-", Some(project(false)), 1, &flags);
}

/// The typed tower position replaces the one the arrangement chose.
#[test]
fn typed_tower_position_replaces_the_arranged_one() {
    let flags = [
        "--arrange=1",
        "--enable-prime-tower=1",
        "--wipe-tower-x=60",
        "--wipe-tower-y=70",
        "--load-filament-ids=1,2",
    ];
    slice("typed-tower-position-", None, 1, &flags);
}

/// A blank colour keeps the project's own (`:3917-3937`).
#[test]
fn typed_blank_colour_keeps_the_project_colour() {
    let flags = ["--arrange=0", "--filament-colour=;#0000FF"];
    slice("typed-blank-colour-", Some(project(false)), 1, &flags);
}

#[test]
fn typed_short_colour_list_keeps_the_other_project_colours() {
    let flags = ["--arrange=0", "--filament-colour=#FF0000"];
    slice("typed-short-colours-", Some(project(false)), 1, &flags);
}

/// Models without a palette get the default colour and white (`:3855-3863`). A colour without a
/// filament is dropped.
#[test]
fn typed_colours_fill_the_palette_of_the_loaded_filaments() {
    for (name, colours) in [
        ("typed-model-blank-", "--filament-colour=;#0000FF"),
        (
            "typed-model-extra-",
            "--filament-colour=#FF0000;#0000FF;#00FF00",
        ),
    ] {
        let flags = ["--arrange=1", "--load-filament-ids=1,2", colours];
        slice(name, None, 1, &flags);
    }
}
