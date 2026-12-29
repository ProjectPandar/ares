use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{OrcaRunner, root};
use crate::{
    case_support::{cli_no_check::run, export_3mf_sliced_rejection::rewrite_project},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const ACP: &str = "planar-cut/align-cross-plate-two-objects.3mf";
const D3P: &str = "planar-cut/distribute-three-objects-two-plates.3mf";
const LAYER: &str = "object-layer-profiles/layer-ranges.3mf";
const SELECTED: &str = "object-layer-profiles/selected-plate.3mf";
const ABSENT: &str = "object-layer-profiles/selected-plate-absent.3mf";
const NONPRINTABLE: &str = "partial-volume/nonprintable-inside.3mf";
const SMALL_BED: &str = "saved-many-plates/smaller-saved-bed.3mf";
const EMPTY_MIDDLE: &str = "saved-many-plates/empty-middle-plate.3mf";
const UNROTATED: &str = "No object is fully inside the print volume. Arrange ran without rotations. If an object only fits the bed when rotated, pass --allow-rotations. Otherwise the plate is empty or an object is larger than the printable area or height.";
const GENERIC: &str = "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.";

fn compare_project(
    (runner, root, tag): (&OrcaRunner, &Path, &str),
    selection: &str,
    flags: &[&str],
    expected_code: Option<i32>,
    error: Option<(&str, Option<u32>)>,
) {
    let input = root.join("project.3mf");
    let mut argv: Vec<OsString> = ["--slice", selection, "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .collect();
    argv.extend(flags.iter().map(OsString::from));
    argv.push(input.into_os_string());
    let native = run(runner.bin(), root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    if let Some(code) = expected_code {
        assert_eq!(
            native.status.code(),
            Some(code),
            "{tag} native: {}",
            String::from_utf8_lossy(&native.stderr)
        );
    }
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{tag} ares: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "{tag} stdout");
    assert_eq!(ares.stderr, native.stderr, "{tag} stderr");
    let native_out = root.join("native/cwd/out");
    let ares_out = root.join("ares/cwd/out");
    if let Some((reason, plate)) = error {
        let expected_stderr =
            plate.map_or_else(String::new, |plate| format!("plate {plate}: {reason}\n"));
        assert_eq!(
            String::from_utf8_lossy(&native.stderr),
            expected_stderr,
            "{tag} native stderr"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(native_out.join("result.json")).unwrap()).unwrap();
        assert_eq!(report["error_string"], reason, "{tag} native result");
    }
    let mut native_names: Vec<_> = fs::read_dir(&native_out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    native_names.sort();
    let mut ares_names: Vec<_> = fs::read_dir(&ares_out)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    ares_names.sort();
    assert_eq!(ares_names, native_names, "{tag} inventory");
    for name in native_names {
        let name_str = name.to_string_lossy();
        let expected = fs::read(native_out.join(&name)).unwrap();
        let actual = fs::read(ares_out.join(&name)).unwrap();
        if name_str == "result.json" {
            assert_eq!(
                result_comparison_bytes(&actual),
                result_comparison_bytes(&expected),
                "{tag} result.json"
            );
        } else if name_str.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(&expected, &actual)
                .unwrap_or_else(|difference| panic!("{tag} {name_str}: {difference}"));
        } else {
            assert_eq!(actual, expected, "{tag} {name_str}");
        }
    }
}

fn compare(
    (runner, tag): (&OrcaRunner, &str),
    (fixture, selection): (&str, &str),
    flags: &[&str],
    expected_code: Option<i32>,
    error: Option<(&str, Option<u32>)>,
) {
    let root = root(&format!("empty-plate-{tag}-"));
    fs::copy(
        repo_root().join("tests/parity").join(fixture),
        root.join("project.3mf"),
    )
    .unwrap();
    compare_project((runner, &root, tag), selection, flags, expected_code, error);
}

fn by_object_project(root: &Path, fixture: &str) -> PathBuf {
    let source = fs::read(repo_root().join("tests/parity").join(fixture)).unwrap();
    let project = rewrite_project(&source, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["print_sequence"] = serde_json::json!("by object");
        settings.to_string()
    });
    let path = root.join("project.3mf");
    fs::write(&path, project).unwrap();
    path
}

#[test]
fn empty_selected_plate_slice_reports_unrotated_reason() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture) in [
        ("crossing", ACP),
        ("distribute", D3P),
        ("layers", LAYER),
        ("selected", SELECTED),
        ("absent", ABSENT),
    ] {
        compare(
            (&runner, tag),
            (fixture, "2"),
            &["--arrange", "1"],
            Some(206),
            Some((UNROTATED, Some(2))),
        );
    }
}

#[test]
fn empty_selected_plate_repetitions_and_zero_rotations_report_unrotated_reason() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture) in [("crossing", ACP), ("distribute", D3P)] {
        compare(
            (&runner, &format!("{tag}-repetitions")),
            (fixture, "2"),
            &["--arrange", "1", "--repetitions", "2"],
            Some(206),
            Some((UNROTATED, Some(2))),
        );
        compare(
            (&runner, &format!("{tag}-zero-rotations")),
            (fixture, "2"),
            &["--arrange", "1", "--allow-rotations=0"],
            Some(206),
            Some((UNROTATED, Some(2))),
        );
    }
}

#[test]
fn nonprintable_inside_empty_plate_reports_unrotated_reason() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(
        (&runner, "nonprintable-inside"),
        (NONPRINTABLE, "1"),
        &["--arrange", "1"],
        Some(206),
        Some((UNROTATED, Some(1))),
    );
}

#[test]
fn preset_bed_resize_reports_unrotated_reason() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/Voron");
    let presets = format!(
        "{};{}",
        profiles
            .join("machine/Voron 2.4 350 0.4 nozzle.json")
            .display(),
        profiles
            .join("process/0.20mm Standard @Voron.json")
            .display()
    );
    // v2.5.5 loads the Voron 2.4 350 bed override and slices plate 2
    // (OrcaSlicer.cpp:4402-4507); the unrotated refusal does not fire.
    compare(
        (&runner, "smaller-bed"),
        (SMALL_BED, "2"),
        &["--load-settings", &presets, "--arrange", "1"],
        Some(0),
        None,
    );
}

#[test]
fn by_object_empty_selected_plate_reports_unrotated_reason() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, flags, error) in [
        ("by-object", &["--arrange", "1"][..], (UNROTATED, Some(2))),
        (
            "by-object-rotations",
            &["--arrange", "1", "--allow-rotations=1"][..],
            (GENERIC, None),
        ),
    ] {
        let root = root(&format!("empty-plate-{tag}-"));
        by_object_project(&root, ACP);
        compare_project((&runner, &root, tag), "2", flags, Some(206), Some(error));
    }
}

#[test]
fn generic_reason_controls_when_rotations_allowed_or_fixed() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture, selection, fixture_flags) in [
        ("crossing-fixed", ACP, "2", &["--arrange", "0"][..]),
        (
            "crossing-rotations",
            ACP,
            "2",
            &["--arrange", "1", "--allow-rotations=1"][..],
        ),
        (
            "crossing-bare-rotations",
            ACP,
            "2",
            &["--arrange", "1", "--allow-rotations"][..],
        ),
        (
            "distribute-rotations",
            D3P,
            "2",
            &["--arrange", "1", "--allow-rotations=1"][..],
        ),
        (
            "nonprintable-rotations",
            NONPRINTABLE,
            "1",
            &["--arrange", "1", "--allow-rotations=1"][..],
        ),
    ] {
        compare(
            (&runner, tag),
            (fixture, selection),
            fixture_flags,
            Some(206),
            Some((GENERIC, None)),
        );
    }
    let presets = {
        let profiles = repo_root().join("OrcaSlicer/resources/profiles/Creality");
        format!(
            "{};{}",
            profiles
                .join("machine/Creality Ender-3 0.4 nozzle.json")
                .display(),
            profiles
                .join("process/0.20mm Standard @Creality Ender3 0.4.json")
                .display()
        )
    };
    compare(
        (&runner, "smaller-bed-ender3"),
        (SMALL_BED, "2"),
        &["--load-settings", &presets, "--arrange", "1"],
        None,
        None,
    );
}

#[test]
fn empty_plate_repetitions_keep_the_import_error() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, flags) in [
        ("empty-import", &["--arrange", "1"][..]),
        (
            "empty-import-repetitions",
            &["--arrange", "1", "--repetitions", "2"][..],
        ),
    ] {
        compare((&runner, tag), (EMPTY_MIDDLE, "2"), flags, Some(250), None);
    }
}
