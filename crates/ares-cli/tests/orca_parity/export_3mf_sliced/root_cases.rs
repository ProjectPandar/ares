#[cfg(target_os = "linux")]
use std::{fs, path::Path};

#[cfg(target_os = "linux")]
use super::super::direct_stl_slice::square_stl;
#[cfg(target_os = "linux")]
use super::{SETTINGS, compare_members, invoke, read_members, write_inputs};
use super::{SavedShape, SlicedInput, sliced_archive_matches_native};
#[cfg(target_os = "linux")]
use crate::OrcaRunner;

#[test]
fn cli_sliced_3mf_from_stl_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Stl);
}

#[test]
fn cli_sliced_3mf_with_fractional_area_matches_native_plate_json() {
    sliced_archive_matches_native(SlicedInput::ChamferedStl);
}

#[test]
fn cli_sliced_3mf_from_saved_project_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Saved(SavedShape::Single));
}

#[test]
fn cli_sliced_3mf_with_two_objects_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Saved(SavedShape::TwoObjects));
}

// Plater::send_gcode (Plater.cpp:21240) and --min-save (OrcaSlicer.cpp:8402-8403) both add SaveStrategy::SkipModel: the print-job file a print host receives.
#[test]
fn cli_min_save_sliced_3mf_from_saved_project_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::MinSave(SavedShape::Single));
}

#[test]
fn cli_min_save_sliced_3mf_with_two_objects_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::MinSave(SavedShape::TwoObjects));
}

#[cfg(target_os = "linux")]
#[test]
fn cli_sliced_3mf_from_arranged_stls_matches_native_archive() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native_cwd = root.join("native-arranged/cwd");
    let ares_cwd = root.join("ares-arranged/cwd");
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
    }
    write_inputs(&native_cwd);
    for (name, edge) in [("large.stl", 180.0), ("medium.stl", 102.0)] {
        fs::write(native_cwd.join(name), square_stl([0.0, 0.0], edge, 1.2)).unwrap();
    }
    for file in [
        "large.stl",
        "medium.stl",
        "machine.json",
        "process.json",
        "filament.json",
    ] {
        fs::copy(native_cwd.join(file), ares_cwd.join(file)).unwrap();
    }
    let argv = [
        SETTINGS.as_slice(),
        &[
            "--slice",
            "0",
            "--arrange",
            "1",
            "--export-3mf",
            "export.3mf",
            "large.stl",
            "medium.stl",
        ],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &native_cwd, &argv), Some(0));
    let native = read_members(&native_cwd.join("export.3mf"));
    assert_eq!(native.len(), 17);
    for plate in [1, 2] {
        let gcode = format!("Metadata/plate_{plate}.gcode");
        let md5 = format!("{gcode}.md5");
        assert!(
            !native
                .iter()
                .find(|entry| entry.name == gcode)
                .unwrap()
                .bytes
                .is_empty()
        );
        assert_eq!(
            native
                .iter()
                .find(|entry| entry.name == md5)
                .unwrap()
                .bytes
                .len(),
            32
        );
    }
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    assert_eq!(
        invoke(ares, &ares_cwd, &argv),
        Some(0),
        "arranged STL export failed in {}",
        ares_cwd.display()
    );
    let actual = read_members(&ares_cwd.join("export.3mf"));
    let gcode_members = actual
        .iter()
        .map(|entry| entry.name.as_str())
        .filter(|name| {
            name.starts_with("Metadata/plate_")
                && (name.ends_with(".gcode.md5") || name.ends_with(".gcode"))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        gcode_members,
        [
            "Metadata/plate_1.gcode.md5",
            "Metadata/plate_2.gcode.md5",
            "Metadata/plate_1.gcode",
            "Metadata/plate_2.gcode",
        ],
        "arranged STL export must write all checksums before G-code"
    );
    compare_members(native, actual);
}

#[test]
fn cli_sliced_3mf_with_translated_model_part_matches_native_archive() {
    sliced_archive_matches_native(SlicedInput::Saved(SavedShape::TwoObjectsWithParts));
}
