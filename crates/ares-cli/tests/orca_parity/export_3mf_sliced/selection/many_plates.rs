//! `--slice N --export-3mf` of projects whose plates differ (`OrcaSlicer.cpp:7180-7193,7341-7360`,
//! `PartPlate.cpp:8422-8454`): one loose G-code file per plate, loaded presets, and the members of
//! sliced and unsliced plates. Spec: docs/architecture/saved-many-plates-sliced-export.md.
use std::{ffi::OsString, fs, path::Path};

use super::super::{
    super::export_3mf::{archive_members, compare_archive_members},
    compare_sliced_archives,
};
use crate::{
    case_support::cli_run as run,
    golden,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[path = "many_plates/images.rs"]
mod images;
#[path = "many_plates/placement.rs"]
mod placement;

const TWO: &str = "two-objects.3mf";
const GAP: &str = "empty-middle-plate.3mf";
const MARKED: &str = "named-not-printable.3mf";
const ACROSS: &str = "across-plate-border.3mf";
const CONFLICT: &str = "touching-objects.3mf";
const OVERHANG: &str = "overhang.3mf";
const SMALLER_BED: &str = "smaller-saved-bed.3mf";
const ARCHIVE: &str = "exported.3mf";

#[derive(Clone, Copy, PartialEq)]
enum Presets {
    Embedded,
    Process,
    Filament,
    Machine,
    Refreshed,
    RefreshedFilament,
    BambuFilament,
}

impl Presets {
    fn argv(self, repo: &Path) -> Vec<OsString> {
        let vendors = repo.join("OrcaSlicer/resources/profiles");
        let profiles = vendors.join("Anycubic");
        let path = |name: &str| profiles.join(name).display().to_string();
        let process = path("process/0.08mm HighDetail @Anycubic Kobra 3 0.4 nozzle.json");
        let filament = path("filament/Anycubic PETG @Anycubic Kobra 3 0.4 nozzle.json");
        let argv = match self {
            Self::Embedded => vec![],
            Self::Process => vec!["--load-settings".into(), process],
            Self::Filament => vec!["--load-filaments".into(), filament],
            Self::Machine => vec![
                "--load-settings".into(),
                format!(
                    "{};{process}",
                    path("machine/Anycubic Kobra 3 0.4 nozzle.json")
                ),
                "--load-filaments".into(),
                filament,
            ],
            Self::Refreshed => vec!["--uptodate".into()],
            Self::RefreshedFilament => {
                vec!["--uptodate".into(), "--load-filaments".into(), filament]
            }
            Self::BambuFilament => {
                let filament = vendors
                    .join("BBL/filament/Bambu PLA Basic @BBL X1C.json")
                    .display()
                    .to_string();
                vec!["--load-filaments".into(), [&*filament; 3].join(";")]
            }
        };
        argv.into_iter().map(OsString::from).collect()
    }
}

#[test]
fn saved_all_plates_publish_one_gcode_file_each_like_native() {
    compare(TWO, Presets::Embedded, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_first_plate_keeps_the_members_of_the_second_like_native() {
    compare(TWO, Presets::Embedded, &["--slice", "1"], &[1]);
}

#[test]
fn saved_second_plate_publishes_its_own_gcode_file_like_native() {
    compare(TWO, Presets::Embedded, &["--slice", "2"], &[2]);
}

#[test]
fn saved_third_plate_after_an_empty_plate_matches_native() {
    compare(GAP, Presets::Embedded, &["--slice", "3"], &[3]);
}

#[test]
fn saved_all_plates_with_an_empty_plate_match_native_failure() {
    rejected(GAP, &["--slice", "0"], &[]);
}

#[test]
fn saved_all_plates_min_save_matches_native() {
    compare(
        TWO,
        Presets::Embedded,
        &["--slice", "0", "--min-save"],
        &[1, 2],
    );
}

#[test]
fn saved_second_plate_min_save_matches_native() {
    compare(TWO, Presets::Process, &["--slice", "2", "--min-save"], &[2]);
}

#[test]
fn saved_all_plates_take_loaded_process_like_native() {
    compare(TWO, Presets::Process, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_first_plate_takes_loaded_presets_like_native() {
    compare(TWO, Presets::Machine, &["--slice", "1"], &[1]);
}

#[test]
fn saved_second_plate_takes_loaded_presets_like_native() {
    compare(TWO, Presets::Machine, &["--slice", "2"], &[2]);
}

#[test]
fn saved_all_plates_take_loaded_filament_like_native() {
    compare(TWO, Presets::Filament, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_all_plates_uptodate_match_native() {
    compare(TWO, Presets::Refreshed, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_second_plate_uptodate_with_loaded_filament_matches_native() {
    compare(TWO, Presets::RefreshedFilament, &["--slice", "2"], &[2]);
}

#[test]
fn saved_all_plates_arranged_match_native() {
    compare(
        TWO,
        Presets::Embedded,
        &["--slice", "0", "--arrange", "1"],
        &[1],
    );
}

#[test]
fn saved_plate_name_lock_and_not_printable_copy_match_native() {
    compare(MARKED, Presets::Embedded, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_second_plate_keeps_its_name_and_lock_like_native() {
    compare(MARKED, Presets::Process, &["--slice", "2"], &[2]);
}

#[test]
fn saved_copy_across_the_plate_border_matches_native() {
    compare(ACROSS, Presets::Embedded, &["--slice", "2"], &[2]);
}

#[test]
fn saved_copy_across_the_plate_border_all_plates_matches_native() {
    compare(ACROSS, Presets::Embedded, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_overhang_all_plates_matches_native() {
    compare(OVERHANG, Presets::Embedded, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_plates_of_a_smaller_bed_uptodate_match_native() {
    compare(SMALLER_BED, Presets::Refreshed, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_second_plate_of_a_smaller_bed_uptodate_matches_native() {
    compare(SMALLER_BED, Presets::Refreshed, &["--slice", "2"], &[2]);
}

#[test]
fn saved_path_conflict_on_the_second_plate_matches_native_failure() {
    rejected(CONFLICT, &["--slice", "0"], &[1]);
}

#[test]
fn saved_selected_path_conflict_matches_native_failure() {
    rejected(CONFLICT, &["--slice", "2"], &[]);
}

#[test]
fn saved_strict_warning_on_the_second_plate_matches_native_failure() {
    rejected(OVERHANG, &["--slice", "0", "--strict"], &[1]);
}

fn compare(fixture: &str, presets: Presets, action: &[&str], plates: &[u32]) {
    run_both((fixture, presets, action), true, plates);
}

fn rejected(fixture: &str, action: &[&str], plates: &[u32]) {
    run_both((fixture, Presets::Embedded, action), false, plates);
}

fn run_both((fixture, presets, action): (&str, Presets, &[&str]), success: bool, plates: &[u32]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let root = runner.work_dir().join("many-plates");
    fs::create_dir_all(&root).unwrap();
    let mut argv = presets.argv(&repo);
    argv.extend(action.iter().map(OsString::from));
    argv.extend(["--outputdir", "out", "--export-3mf", ARCHIVE].map(OsString::from));
    argv.push(
        repo.join("tests/parity/saved-many-plates")
            .join(fixture)
            .into(),
    );
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let stderr =
        |output: &std::process::Output| String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(native.status.success(), success, "Native exit at {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit at {root:?}: {}",
        stderr(&ares)
    );
    assert_eq!(stderr(&ares), stderr(&native), "stderr at {root:?}");
    if !action.contains(&"--orient") {
        assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    }
    let [native, ares] = ["native", "ares"].map(|engine| root.join(engine).join("cwd/out"));
    let mut expected = vec!["result.json".to_owned()];
    if success {
        expected.push(ARCHIVE.to_owned());
    }
    expected.extend(plates.iter().map(|plate| format!("plate_{plate}.gcode")));
    expected.sort_unstable();
    for out in [&native, &ares] {
        assert_eq!(
            super::super::super::direct_stl_slice::inventory(out),
            expected,
            "files in {out:?}"
        );
    }
    let report = |out: &Path| result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
    assert_eq!(report(&ares), report(&native), "report at {root:?}");
    for plate in plates {
        let gcode = |out: &Path| fs::read(out.join(format!("plate_{plate}.gcode"))).unwrap();
        golden::compare_ordered_bytes_generator_only(&gcode(&native), &gcode(&ares))
            .unwrap_or_else(|error| panic!("plate {plate} at {root:?}: {error}"));
    }
    if success {
        if plates.is_empty() {
            compare_archive_members(
                &archive_members(&native.join(ARCHIVE)),
                &archive_members(&ares.join(ARCHIVE)),
                &ares.join(ARCHIVE),
            );
        } else {
            compare_sliced_archives(&native.join(ARCHIVE), &ares.join(ARCHIVE));
        }
    }
}
