use std::{fs, path::Path};

use md5::{Digest, Md5};
use serde_json::{Value, json};

use super::super::direct_stl_slice::{inventory, normalized_gcode, normalized_report};
use super::{
    GCODE, OrcaRunner, SETTINGS, compare_sliced_archives, invoke, read_members,
    uptodate::installed_ares,
};

const ARCHIVE: &str = "exported.3mf";
const LOOSE_GCODE: &str = "plate_1.gcode";
const ROD: &str = "extruder_clearance_dist_to_rod";
const SETTINGS_MEMBER: &str = "Metadata/project_settings.config";
const SETTINGS_REPLACEMENT: &str = "machine-replacement.json";
const FILAMENT_REPLACEMENT: &str = "filament-replacement.json";

#[derive(Clone, Copy)]
struct Replacement {
    settings: bool,
    filaments: bool,
}

#[test]
fn saved_embedded_presets_matrix_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: false,
    });
}

#[test]
fn saved_settings_replacement_matrix_matches_native() {
    run_matrix(Replacement {
        settings: true,
        filaments: false,
    });
}

#[test]
fn saved_filaments_replacement_matrix_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: true,
    });
}

#[test]
fn saved_combined_replacement_matrix_matches_native() {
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
    for orient in ["0", "1"] {
        let saved = native_saved_prism(&runner, root, orient);
        for outputdir in [false, true] {
            check(
                &runner,
                &ares,
                root,
                &saved,
                replacement,
                (orient, outputdir),
            );
        }
    }
}

struct SavedPrism {
    bytes: Vec<u8>,
    machine: Vec<u8>,
    filament: Vec<u8>,
}

fn native_saved_prism(runner: &OrcaRunner, root: &Path, orient: &str) -> SavedPrism {
    let create = root.join(format!("setup-{orient}/create/cwd"));
    let resave = root.join(format!("setup-{orient}/resave/cwd"));
    fs::create_dir_all(&create).unwrap();
    fs::create_dir_all(&resave).unwrap();
    fs::write(
        create.join("model.3mf"),
        super::super::cli_orient_3mf_slice::prism_3mf(),
    )
    .unwrap();
    super::super::export_stl::write_native_presets(&create);
    let machine: Value =
        serde_json::from_slice(&fs::read(create.join("machine.json")).unwrap()).unwrap();
    assert_eq!(machine[ROD], json!("33"));
    let mut save = vec!["--orient", orient];
    save.extend(SETTINGS);
    save.extend(["--export-3mf", "saved.3mf", "model.3mf"]);
    assert_eq!(invoke(runner.bin(), &create, &save), Some(0));
    fs::copy(create.join("saved.3mf"), resave.join("saved.3mf")).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--export-3mf", "resaved.3mf", "saved.3mf"]
        ),
        Some(0)
    );
    SavedPrism {
        bytes: fs::read(resave.join("resaved.3mf")).unwrap(),
        machine: fs::read(create.join("machine.json")).unwrap(),
        filament: fs::read(create.join("filament.json")).unwrap(),
    }
}

fn check(
    runner: &OrcaRunner,
    ares_bin: &Path,
    root: &Path,
    saved: &SavedPrism,
    replacement: Replacement,
    (orient, outputdir): (&str, bool),
) {
    let label = format!(
        "replacement-{}{}-orient-{orient}-outputdir-{outputdir}",
        u8::from(replacement.settings),
        u8::from(replacement.filaments),
    );
    let native = root.join(&label).join("native/cwd");
    let ares = root.join(&label).join("ares/cwd");
    let mut settings_replacement = None;
    if replacement.settings {
        let mut machine: Value = serde_json::from_slice(&saved.machine).unwrap();
        machine[ROD] = json!("46");
        settings_replacement = Some(serde_json::to_vec(&machine).unwrap());
    }
    let mut filament_replacement = None;
    if replacement.filaments {
        let mut filament: Value = serde_json::from_slice(&saved.filament).unwrap();
        assert_eq!(filament["filament_density"], json!(["1.27"]));
        filament["filament_density"] = json!(["1.67"]);
        if filament.get("filament_extruder_variant").is_none() {
            filament["filament_extruder_variant"] = json!(["Direct Drive Standard"]);
        }
        filament_replacement = Some(serde_json::to_vec(&filament).unwrap());
    }
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        if outputdir {
            fs::create_dir(cwd.join("out")).unwrap();
        }
        fs::write(cwd.join("resaved.3mf"), &saved.bytes).unwrap();
        if let Some(machine) = &settings_replacement {
            fs::write(cwd.join(SETTINGS_REPLACEMENT), machine).unwrap();
        }
        if let Some(filament) = &filament_replacement {
            fs::write(cwd.join(FILAMENT_REPLACEMENT), filament).unwrap();
        }
    }
    let mut args = vec!["--debug", "0", "--slice", "1"];
    if outputdir {
        args.extend(["--outputdir", "out"]);
    }
    args.extend(["--export-3mf", ARCHIVE]);
    if replacement.settings {
        args.extend(["--load-settings", SETTINGS_REPLACEMENT]);
    }
    if replacement.filaments {
        args.extend(["--load-filaments", FILAMENT_REPLACEMENT]);
    }
    args.push("resaved.3mf");
    assert_eq!(
        invoke(runner.bin(), &native, &args),
        Some(0),
        "Native at {label}"
    );
    assert_eq!(invoke(ares_bin, &ares, &args), Some(0), "Ares at {label}");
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
        assert!(!cwd.join(LOOSE_GCODE).exists(), "{label} loose G-code");
    }
    if outputdir {
        let expected = vec![
            ARCHIVE.to_owned(),
            LOOSE_GCODE.to_owned(),
            "result.json".to_owned(),
        ];
        assert_eq!(inventory(&native_out), expected, "{label} Native out");
        assert_eq!(inventory(&ares_out), expected, "{label} Ares out");
        assert!(
            normalized_gcode(&native_out.join(LOOSE_GCODE))
                == normalized_gcode(&ares_out.join(LOOSE_GCODE)),
            "{label} loose G-code"
        );
    }
    let report = normalized_report(&native_out);
    assert_eq!(report["plate_index"], 1, "{label}");
    assert_eq!(report["sliced_plates"][0]["id"], 1, "{label}");
    assert_eq!(normalized_report(&ares_out), report, "{label} report");
    let native_archive = native_out.join(ARCHIVE);
    let ares_archive = ares_out.join(ARCHIVE);
    compare_sliced_archives(&native_archive, &ares_archive);
    let expected = (
        if replacement.settings { "46" } else { "33" },
        if replacement.filaments {
            "1.67"
        } else {
            "1.27"
        },
    );
    assert_archive(&native_archive, expected, label.as_str());
    assert_archive(&ares_archive, expected, label.as_str());
    if outputdir {
        for out in [&native_out, &ares_out] {
            let loose = fs::read(out.join(LOOSE_GCODE)).unwrap();
            let members = read_members(&out.join(ARCHIVE));
            let member = |name: &str| {
                &members
                    .iter()
                    .find(|entry| entry.name == name)
                    .unwrap()
                    .bytes
            };
            assert_eq!(&loose, member(GCODE), "{label} loose bytes in {out:?}");
            assert_eq!(
                member("Metadata/plate_1.gcode.md5").as_slice(),
                format!("{:X}", Md5::digest(&loose)).as_bytes(),
                "{label} loose md5 in {out:?}"
            );
        }
    }
}

fn assert_archive(archive: &Path, (rod, density): (&str, &str), label: &str) {
    let members = read_members(archive);
    let member = |name: &str| {
        &members
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .bytes
    };
    let settings: Value = serde_json::from_slice(member(SETTINGS_MEMBER)).unwrap();
    assert_eq!(settings[ROD], rod, "{label} settings in {archive:?}");
    assert_eq!(
        settings["wall_loops"], "2",
        "{label} omitted process in {archive:?}"
    );
    assert_eq!(
        settings["filament_density"],
        json!([density]),
        "{label} settings in {archive:?}"
    );
    let gcode = std::str::from_utf8(member(GCODE)).unwrap();
    for line in [
        format!("; {ROD} = {rod}"),
        format!("; filament_density = {density}"),
        "; wall_loops = 2".to_owned(),
    ] {
        assert!(
            gcode.lines().any(|actual| actual == line),
            "{label} missing {line:?} in {archive:?}"
        );
    }
    let result: Value =
        serde_json::from_slice(&fs::read(archive.parent().unwrap().join("result.json")).unwrap())
            .unwrap();
    assert_eq!(result["wall_loops"], 2, "{label} report in {archive:?}");
}
