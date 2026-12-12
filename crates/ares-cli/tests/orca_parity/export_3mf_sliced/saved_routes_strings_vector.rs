use std::fs;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use serde_json::{Value, json};

use super::compare_sliced_archives;
use super::saved_routes::{
    UNSLICED_FIXTURE, assert_archive_settings, assert_saved_slice, compare_report, run_pair,
    run_pair_with_fixture, run_saved_slice,
};

#[test]
fn saved_slice_strings_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; filament_type = PLA");
}

#[test]
fn saved_slice_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG"]);
    assert_saved_slice(&pair, "; filament_type = PETG");
}

#[test]
fn saved_slice_semicolon_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG;ABS"]);
    assert_saved_slice(&pair, "; filament_type = PETG;ABS");
}

#[test]
fn saved_slice_quoted_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=\"PETG;ABS\""]);
    assert_saved_slice(&pair, "; filament_type = \"PETG;ABS\"");
}

#[test]
fn saved_slice_tab_escape_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=\"a\\tb\""]);
    assert_saved_slice(&pair, "; filament_type = atb");
}

#[test]
fn saved_slice_comma_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG,ABS"]);
    assert_saved_slice(&pair, "; filament_type = PETG,ABS");
}

#[test]
fn saved_slice_detached_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type", "PETG"]);
    assert_saved_slice(&pair, "; filament_type = PETG");
}

#[test]
fn saved_slice_repeated_strings_matches_native() {
    let pair = run_saved_slice(&["--filament-type=PETG", "--filament-type=ABS"]);
    assert_saved_slice(&pair, "; filament_type = PETG;ABS");
}

#[test]
fn saved_slice_filament_notes_matches_native() {
    let pair = run_saved_slice(&["--filament-notes=hello"]);
    assert_saved_slice(&pair, "; filament_notes = hello");
}

#[test]
fn saved_slice_post_process_matches_native() {
    let pair = run_saved_slice(&["--post-process=foo"]);
    assert_saved_slice(&pair, "; post_process = foo");
}

#[test]
fn saved_slice_detached_post_process_matches_native() {
    let pair = run_saved_slice(&["--post-process", "foo"]);
    assert_saved_slice(&pair, "; post_process = foo");
}

#[test]
fn saved_slice_joined_post_process_matches_native() {
    let pair = run_saved_slice(&["--post-process=a;b"]);
    assert_saved_slice(&pair, "; post_process = a;b");
}

#[test]
fn saved_slice_repeated_post_process_matches_native() {
    let pair = run_saved_slice(&["--post-process=a", "--post-process=b"]);
    assert_saved_slice(&pair, "; post_process = a;b");
}

#[test]
fn saved_slice_post_process_script_is_not_run_matches_native() {
    let script = std::env::temp_dir().join(format!(
        "ares-post-process-marker-{}.sh",
        std::process::id()
    ));
    fs::write(
        &script,
        "#!/bin/sh\nprintf 'POSTPROCESS_MARKER\\n' >> \"$1\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let operand = format!("--post-process={}", script.display());
    let pair = run_saved_slice(&[&operand]);
    assert_saved_slice(&pair, &format!("; post_process = {}", script.display()));
    for cwd in [&pair.native, &pair.ares] {
        let gcode = fs::read_to_string(cwd.join("out/plate_1.gcode")).unwrap();
        assert!(
            !gcode.contains("POSTPROCESS_MARKER"),
            "script must not run at {cwd:?}"
        );
    }
    let _ = fs::remove_file(&script);
}

#[test]
fn saved_slice_export_post_process_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--export-3mf",
        "exported.3mf",
        "--post-process=foo",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join("exported.3mf"),
        "post_process",
        json!(["foo"]),
    );
    assert_archive_settings(
        &pair.ares.join("exported.3mf"),
        "post_process",
        json!(["foo"]),
    );
    compare_sliced_archives(
        &pair.native.join("exported.3mf"),
        &pair.ares.join("exported.3mf"),
    );
}

#[test]
fn saved_unsliced_export_post_process_matches_native() {
    let pair = run_pair_with_fixture(
        &[
            "--debug",
            "0",
            "--export-3mf",
            "exported.3mf",
            "--post-process=foo",
            "saved.3mf",
        ],
        UNSLICED_FIXTURE,
    );
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join("exported.3mf"),
        "post_process",
        json!(["foo"]),
    );
    assert_archive_settings(
        &pair.ares.join("exported.3mf"),
        "post_process",
        json!(["foo"]),
    );
}

#[test]
fn saved_settings_export_post_process_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--export-settings=-",
        "--post-process=foo",
        "saved.3mf",
    ]);
    let native: Value = serde_json::from_slice(
        &fs::read(pair.native.parent().unwrap().join("stdout.log")).unwrap(),
    )
    .unwrap();
    let ares: Value =
        serde_json::from_slice(&fs::read(pair.ares.parent().unwrap().join("stdout.log")).unwrap())
            .unwrap();
    assert_eq!(native, ares, "effective settings");
    assert_eq!(native["post_process"], json!(["foo"]));
}

#[test]
fn saved_slice_filament_dev_ams_drying_matches_native() {
    let pair = run_saved_slice(&["--filament-dev-ams-drying-ams-limitations=1"]);
    assert_saved_slice(&pair, "; filament_dev_ams_drying_ams_limitations = 1");
}

#[test]
fn saved_slice_joined_filament_dev_ams_drying_matches_native() {
    let pair = run_saved_slice(&["--filament-dev-ams-drying-ams-limitations=1;0"]);
    assert_saved_slice(&pair, "; filament_dev_ams_drying_ams_limitations = 1;0");
}

#[test]
fn saved_slice_detached_filament_dev_ams_drying_matches_native() {
    let pair = run_saved_slice(&["--filament-dev-ams-drying-ams-limitations", "1"]);
    assert_saved_slice(&pair, "; filament_dev_ams_drying_ams_limitations = 1");
}

#[test]
fn saved_slice_repeated_filament_dev_ams_drying_matches_native() {
    let pair = run_saved_slice(&[
        "--filament-dev-ams-drying-ams-limitations=1",
        "--filament-dev-ams-drying-ams-limitations=0",
    ]);
    assert_saved_slice(&pair, "; filament_dev_ams_drying_ams_limitations = 1;0");
}

#[test]
fn saved_slice_parallel_printheads_bed_exclude_areas_matches_native() {
    let pair = run_saved_slice(&["--parallel-printheads-bed-exclude-areas=0x0,10x0,10x10,0x10"]);
    assert_saved_slice(
        &pair,
        "; parallel_printheads_bed_exclude_areas = 0x0,10x0,10x10,0x10",
    );
}

#[test]
fn saved_slice_export_filament_dev_ams_drying_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--export-3mf",
        "exported.3mf",
        "--filament-dev-ams-drying-ams-limitations=1",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join("exported.3mf"),
        "filament_dev_ams_drying_ams_limitations",
        json!(["1"]),
    );
    assert_archive_settings(
        &pair.ares.join("exported.3mf"),
        "filament_dev_ams_drying_ams_limitations",
        json!(["1"]),
    );
    compare_sliced_archives(
        &pair.native.join("exported.3mf"),
        &pair.ares.join("exported.3mf"),
    );
}

#[test]
fn saved_slice_export_parallel_printheads_bed_exclude_areas_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--export-3mf",
        "exported.3mf",
        "--parallel-printheads-bed-exclude-areas=0x0,10x0,10x10,0x10",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join("exported.3mf"),
        "parallel_printheads_bed_exclude_areas",
        json!(["0x0,10x0,10x10,0x10"]),
    );
    assert_archive_settings(
        &pair.ares.join("exported.3mf"),
        "parallel_printheads_bed_exclude_areas",
        json!(["0x0,10x0,10x10,0x10"]),
    );
    compare_sliced_archives(
        &pair.native.join("exported.3mf"),
        &pair.ares.join("exported.3mf"),
    );
}
