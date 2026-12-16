#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::{Value, json};

use super::super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::super::{
    OrcaRunner, compare_sliced_archives, invoke, read_members, uptodate::installed_ares,
};

const ARCHIVE: &str = "exported.3mf";
const LOOSE_GCODE: &str = "plate_1.gcode";
const GCODE: &str = "Metadata/plate_1.gcode";
const ROD: &str = "extruder_clearance_dist_to_rod";
const SETTINGS_REPLACEMENT: &str = "machine-replacement.json";
const FILAMENT_REPLACEMENT: &str = "filament-replacement.json";

#[derive(Clone, Copy)]
struct Replacement {
    settings: bool,
    filaments: bool,
}

struct Fixture {
    saved: Vec<u8>,
    machine: Vec<u8>,
    filament: Vec<u8>,
}

#[test]
fn saved_selector_zero_embedded_presets_publication_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: false,
    });
}

#[test]
fn saved_selector_zero_settings_replacement_publication_matches_native() {
    run_matrix(Replacement {
        settings: true,
        filaments: false,
    });
}

#[test]
fn saved_selector_zero_filaments_replacement_publication_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: true,
    });
}

#[test]
fn saved_selector_zero_combined_replacement_publication_matches_native() {
    run_matrix(Replacement {
        settings: true,
        filaments: true,
    });
}

fn run_matrix(replacement: Replacement) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let ares = installed_ares(root);
    let fixture = native_fixture(&runner, root);
    for outputdir in [false, true] {
        for min_save in [false, true] {
            check(
                (&runner, &ares, root),
                &fixture,
                replacement,
                (outputdir, min_save),
            );
        }
    }
}

fn native_fixture(runner: &OrcaRunner, root: &Path) -> Fixture {
    let create = root.join("fixture/create/cwd");
    let resave = root.join("fixture/resave/cwd");
    fs::create_dir_all(&create).unwrap();
    fs::create_dir_all(&resave).unwrap();
    fs::write(
        create.join("model.3mf"),
        super::super::super::cli_orient_3mf_slice::prism_3mf(),
    )
    .unwrap();
    super::super::super::export_stl::write_native_presets(&create);
    let machine = fs::read(create.join("machine.json")).unwrap();
    let filament = fs::read(create.join("filament.json")).unwrap();
    let mut save = vec![
        "--orient",
        "0",
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
        "--export-3mf",
        "saved.3mf",
        "model.3mf",
    ];
    assert_eq!(
        invoke(runner.bin(), &create, &save),
        Some(0),
        "Native saved fixture"
    );
    fs::copy(create.join("saved.3mf"), resave.join("saved.3mf")).unwrap();
    save.clear();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--export-3mf", "resaved.3mf", "saved.3mf"]
        ),
        Some(0),
        "Native resaved fixture"
    );
    Fixture {
        saved: fs::read(resave.join("resaved.3mf")).unwrap(),
        machine,
        filament,
    }
}

fn check(
    (runner, ares_bin, root): (&OrcaRunner, &Path, &Path),
    fixture: &Fixture,
    replacement: Replacement,
    (outputdir, min_save): (bool, bool),
) {
    let label = format!(
        "export-slice0-{}{}-out{}-min{}",
        u8::from(replacement.settings),
        u8::from(replacement.filaments),
        u8::from(outputdir),
        u8::from(min_save),
    );
    let native = root.join(&label).join("native/cwd");
    let ares = root.join(&label).join("ares/cwd");
    let mut settings = None;
    if replacement.settings {
        let mut machine: Value = serde_json::from_slice(&fixture.machine).unwrap();
        machine[ROD] = json!("46");
        settings = Some(serde_json::to_vec(&machine).unwrap());
    }
    let mut filament = None;
    if replacement.filaments {
        let mut value: Value = serde_json::from_slice(&fixture.filament).unwrap();
        value["filament_density"] = json!(["1.67"]);
        if value.get("filament_extruder_variant").is_none() {
            value["filament_extruder_variant"] = json!(["Direct Drive Standard"]);
        }
        filament = Some(serde_json::to_vec(&value).unwrap());
    }
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        fs::write(cwd.join("resaved.3mf"), &fixture.saved).unwrap();
        if let Some(bytes) = &settings {
            fs::write(cwd.join(SETTINGS_REPLACEMENT), bytes).unwrap();
        }
        if let Some(bytes) = &filament {
            fs::write(cwd.join(FILAMENT_REPLACEMENT), bytes).unwrap();
        }
        if outputdir {
            fs::create_dir(cwd.join("out")).unwrap();
        }
    }
    let mut argv = vec!["--debug", "0", "--slice", "0"];
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    if min_save {
        argv.push("--min-save");
    }
    argv.extend(["--export-3mf", ARCHIVE]);
    if replacement.settings {
        argv.extend(["--load-settings", SETTINGS_REPLACEMENT]);
    }
    if replacement.filaments {
        argv.extend(["--load-filaments", FILAMENT_REPLACEMENT]);
    }
    argv.push("resaved.3mf");
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "{label} Native"
    );
    assert_eq!(invoke(ares_bin, &ares, &argv), Some(0), "{label} Ares");
    for cwd in [&native, &ares] {
        for stream in ["stdout.log", "stderr.log"] {
            assert!(
                fs::read(cwd.parent().unwrap().join(stream))
                    .unwrap()
                    .is_empty(),
                "{label} {stream}"
            );
        }
    }
    let native_out = if outputdir {
        native.join("out")
    } else {
        native.clone()
    };
    let ares_out = if outputdir {
        ares.join("out")
    } else {
        ares.clone()
    };
    let mut expected_cwd = vec!["resaved.3mf".to_owned()];
    if replacement.settings {
        expected_cwd.push(SETTINGS_REPLACEMENT.to_owned());
    }
    if replacement.filaments {
        expected_cwd.push(FILAMENT_REPLACEMENT.to_owned());
    }
    if outputdir {
        expected_cwd.push("out".to_owned());
    } else {
        expected_cwd.extend([ARCHIVE.to_owned(), "result.json".to_owned()]);
    }
    expected_cwd.sort_unstable();
    for cwd in [&native, &ares] {
        let mut files = inventory(cwd);
        files.retain(|file| file != "00000.log");
        assert_eq!(files, expected_cwd, "{label} inventory in {cwd:?}");
        assert!(
            !cwd.join(LOOSE_GCODE).exists(),
            "{label} loose gcode in {cwd:?}"
        );
    }
    if outputdir {
        let expected = vec![
            ARCHIVE.to_owned(),
            LOOSE_GCODE.to_owned(),
            "result.json".to_owned(),
        ];
        assert_eq!(inventory(&native_out), expected, "{label} Native out");
        assert_eq!(inventory(&ares_out), expected, "{label} Ares out");
        assert_eq!(
            normalized_gcode(&native_out.join(LOOSE_GCODE)),
            normalized_gcode(&ares_out.join(LOOSE_GCODE)),
            "{label} loose gcode"
        );
        for out in [&native_out, &ares_out] {
            let loose = fs::read(out.join(LOOSE_GCODE)).unwrap();
            let members = read_members(&out.join(ARCHIVE));
            let member = &members
                .iter()
                .find(|entry| entry.name == GCODE)
                .unwrap()
                .bytes;
            assert_eq!(&loose, member, "{label} loose gcode in {out:?}");
        }
    }
    let report = normalized_report(&native_out);
    assert_eq!(report["return_code"], 0, "{label} return_code");
    assert_eq!(report["plate_index"], 0, "{label} plate_index");
    assert_eq!(report["sliced_plates"][0]["id"], 1, "{label} plate id");
    assert_eq!(normalized_report(&ares_out), report, "{label} report");
    compare_sliced_archives(&native_out.join(ARCHIVE), &ares_out.join(ARCHIVE));
}
