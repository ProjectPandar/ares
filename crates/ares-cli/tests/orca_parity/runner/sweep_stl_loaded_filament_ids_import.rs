#![cfg(target_os = "linux")]

//! Edge cases: AMF grounding, assembly tower settings, selected-plate import
//! emptiness (`bbs_3mf.cpp:2202-2220,2503-2515`) and zero filament slots
//! (`OrcaSlicer.cpp:1936,1978,5729-5812`).

use std::{ffi::OsString, fs, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};
use crate::{
    case_support::{cli_inventory, cli_run as run},
    native_wall_clock::result_comparison_bytes,
};

fn compare_rejection(root: &Path, argv: &[OsString], runner: &OrcaRunner, expected: i32) {
    let native = run(runner.bin(), root, "native", argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    assert_eq!(
        native.status.code(),
        Some(expected),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory differs at {root:?}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result report differs at {root:?}"
    );
}

fn plain_two_plates(repo: &Path, root: &Path) -> std::path::PathBuf {
    let project = fs::read(repo.join("tests/parity/validation/print-bed-two-plates.3mf")).unwrap();
    let plain = super::profile_entry::plater_archive::rewrite_archive(&project, |name, text| {
        if name != "3D/3dmodel.model" {
            return None;
        }
        Some(
            text.replace(
                r#"<metadata name="Application">BambuStudio-02.06.00.51</metadata>"#,
                r#"<metadata name="Application">PrusaSlicer-2.8.1</metadata>"#,
            )
            .replace(r#" <metadata name="OrcaSlicer">2.4.2</metadata>"#, ""),
        )
    });
    let path = root.join("two-plates-plain.3mf");
    fs::write(&path, plain).unwrap();
    path
}

fn profiles(
    repo: &Path,
    machine: &str,
    process: Option<&str>,
    filament: &str,
) -> (OsString, String) {
    let root = repo.join("OrcaSlicer/resources/profiles");
    let machine = root.join(machine);
    let settings = match process {
        Some(process) => format!("{};{}", machine.display(), root.join(process).display()),
        None => machine.display().to_string(),
    };
    let filament = root.join(filament);
    (
        OsString::from(settings),
        format!("{};{}", filament.display(), filament.display()),
    )
}

fn ender_profiles(repo: &Path) -> (OsString, String) {
    profiles(
        repo,
        "Creality/machine/Creality Ender-3 0.4 nozzle.json",
        Some("Creality/process/0.20mm Standard @Creality Ender3 0.4.json"),
        "Creality/filament/Creality Hyper PLA-CF @Ender-5Max-all.json",
    )
}

fn x1c_profiles(repo: &Path) -> (OsString, String) {
    profiles(
        repo,
        "BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
        Some("BBL/process/0.20mm Standard @BBL X1C.json"),
        "BBL/filament/Bambu PLA Basic @BBL X1C.json",
    )
}

fn x2d_profiles(repo: &Path) -> (OsString, String) {
    profiles(
        repo,
        "BBL/machine/Bambu Lab X2D 0.4 nozzle.json",
        None,
        "BBL/filament/Bambu PLA Basic @BBL X2D 0.4 nozzle.json",
    )
}

fn temp_root(prefix: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

#[test]
fn multi_object_amf_grounded_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-filament-id-amf-ground-");
    let repo = super::repo_root();
    let amf = repo.join("tests/parity/export-stl-direct/multi.amf");
    let stl = repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
    for (printer, (settings, filaments)) in [
        ("ender3", ender_profiles(&repo)),
        ("x1c", x1c_profiles(&repo)),
    ] {
        let base = || {
            vec![
                OsString::from("--outputdir"),
                OsString::from("out"),
                OsString::from("--slice"),
                OsString::from("0"),
                OsString::from("--load-settings"),
                settings.clone(),
                OsString::from("--load-filaments"),
                OsString::from(filaments.clone()),
            ]
        };
        for (case, extra, models) in [
            ("single", vec![], vec![amf.clone()]),
            (
                "single-arranged",
                vec![OsString::from("--arrange"), OsString::from("1")],
                vec![amf.clone()],
            ),
            (
                "stl-amf-arranged",
                vec![OsString::from("--arrange"), OsString::from("1")],
                vec![stl.clone(), amf.clone()],
            ),
        ] {
            let mut argv = base();
            argv.extend(extra);
            argv.extend(models.into_iter().map(|path| path.into_os_string()));
            compare_cli(&root.join(printer).join(case), &argv, &runner);
        }
    }
}

#[test]
fn assembly_loaded_filament_ids_tower_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-filament-id-assembly-");
    let repo = super::repo_root();
    let (settings, filaments) = ender_profiles(&repo);
    let stl = repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
    for ids in ["1,2", "2,1"] {
        let argv = vec![
            OsString::from("--outputdir"),
            OsString::from("out"),
            OsString::from("--slice"),
            OsString::from("0"),
            OsString::from("--load-settings"),
            settings.clone(),
            OsString::from("--load-filaments"),
            OsString::from(filaments.clone()),
            OsString::from("--assemble"),
            OsString::from("--load-filament-ids"),
            OsString::from(ids),
            OsString::from("--arrange"),
            OsString::from("1"),
            stl.clone().into_os_string(),
            stl.clone().into_os_string(),
        ];
        compare_cli(&root.join(ids.replace(',', "-")), &argv, &runner);
    }
}

#[test]
fn slice_one_empty_selected_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-filament-id-slice-one-empty-");
    let repo = super::repo_root();
    let plain = plain_two_plates(&repo, &root);
    let stl = repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
    let orca = repo.join("tests/parity/validation/print-bed-two-plates.3mf");
    let (settings, filaments) = ender_profiles(&repo);
    let base = || {
        vec![
            OsString::from("--outputdir"),
            OsString::from("out"),
            OsString::from("--slice"),
            OsString::from("1"),
            OsString::from("--load-settings"),
            settings.clone(),
            OsString::from("--load-filaments"),
            OsString::from(filaments.clone()),
            OsString::from("--arrange"),
            OsString::from("1"),
        ]
    };
    let cases = [
        ("plain-only", vec![plain.clone()], None),
        ("stl-plain", vec![stl.clone(), plain.clone()], None),
        ("stl-orca", vec![stl.clone(), orca.clone()], None),
        ("stl-orca-ids", vec![stl.clone(), orca], Some("2,2")),
    ];
    for (name, models, ids) in cases {
        let mut argv = base();
        if let Some(ids) = ids {
            argv.extend([OsString::from("--load-filament-ids"), OsString::from(ids)]);
        }
        argv.extend(models.into_iter().map(|path| path.into_os_string()));
        compare_rejection(&root.join(name), &argv, &runner, 250);
    }
}

fn one_empty_plate_metadata(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<plate>") {
        result.push_str(&rest[..start]);
        let end = rest[start..].find("</plate>").unwrap() + start + "</plate>".len();
        let mut block = rest[start..end].to_owned();
        while let Some(ms) = block.find("<model_instance>") {
            let me =
                block[ms..].find("</model_instance>").unwrap() + ms + "</model_instance>".len();
            block.replace_range(ms..me, "");
        }
        if block.contains("key=\"plater_id\" value=\"1\"") {
            result.push_str(&block);
        }
        rest = &rest[end..];
    }
    result.push_str(rest);
    result
}

fn one_empty_plate_archive(source: &[u8], plain: bool) -> Vec<u8> {
    let bbl = super::profile_entry::plater_archive::rewrite_archive(source, |name, text| {
        (name == "Metadata/model_settings.config").then(|| one_empty_plate_metadata(text))
    });
    if !plain {
        return bbl;
    }
    super::profile_entry::plater_archive::rewrite_archive(&bbl, |name, text| {
        (name == "3D/3dmodel.model").then(|| {
            text.lines()
                .filter(|line| {
                    !line.contains("name=\"Application\"") && !line.contains("name=\"OrcaSlicer\"")
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
    })
}

#[test]
fn one_empty_plate_record_obeys_plate_selection_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-filament-id-one-empty-plate-");
    let repo = super::repo_root();
    let source = fs::read(repo.join("tests/parity/validation/print-bed-two-plates.3mf")).unwrap();
    let bbl_path = root.join("one-plate-bbl.3mf");
    fs::write(&bbl_path, one_empty_plate_archive(&source, false)).unwrap();
    let plain_path = root.join("one-plate-plain.3mf");
    fs::write(&plain_path, one_empty_plate_archive(&source, true)).unwrap();
    let stl = repo.join("tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
    let (settings, filaments) = ender_profiles(&repo);
    for (label, model) in [("bbl", bbl_path), ("plain", plain_path)] {
        for (slice, expected) in [("1", Some(250)), ("0", (label == "bbl").then_some(252))] {
            let case = root.join(format!("{label}-slice{slice}"));
            fs::create_dir_all(&case).unwrap();
            let argv = vec![
                OsString::from("--outputdir"),
                OsString::from("out"),
                OsString::from("--slice"),
                OsString::from(slice),
                OsString::from("--load-settings"),
                settings.clone(),
                OsString::from("--load-filaments"),
                filaments.clone().into(),
                OsString::from("--arrange"),
                OsString::from("1"),
                stl.clone().into_os_string(),
                model.clone().into_os_string(),
            ];
            match expected {
                Some(code) => compare_rejection(&case, &argv, &runner, code),
                None => compare_cli(&case, &argv, &runner),
            }
        }
    }
}

#[test]
fn x2d_zero_loaded_filament_id_obj_tower_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-filament-id-x2d-zero-obj-");
    let repo = super::repo_root();
    let (settings, filaments) = x2d_profiles(&repo);
    let obj = repo.join("tests/parity/export-stl-direct/cube.obj");
    let argv = vec![
        OsString::from("--outputdir"),
        OsString::from("out"),
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--load-settings"),
        settings,
        OsString::from("--load-filaments"),
        filaments.into(),
        OsString::from("--arrange"),
        OsString::from("1"),
        OsString::from("--load-filament-ids"),
        OsString::from("0,2"),
        obj.clone().into_os_string(),
        obj.into_os_string(),
    ];
    compare_cli(&root, &argv, &runner);
}
