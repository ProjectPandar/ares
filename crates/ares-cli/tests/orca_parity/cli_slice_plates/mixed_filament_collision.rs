//! Mixed-filament bed-exclusion expansion (`Print.cpp:170-216`,
//! `FilamentMixer.cpp:520-537`) on the layered validation path.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::Value;

use crate::{
    artifacts, case_support::cli_no_check::run, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

#[test]
fn mixed_filament_collision_volume_layered_matches_native() {
    verify_mixed_filament_slice(
        &mixed_filament_project("0x0,2x0,2x2,0x2"),
        "mixed-filament-collision.3mf",
        true,
    );
}

#[test]
fn mixed_filament_collision_volume_full_bed_refused_like_native() {
    verify_mixed_filament_slice(
        &mixed_filament_project("0x0,250x0,250x250,0x250"),
        "mixed-filament-full-collision.3mf",
        false,
    );
}

fn mixed_filament_project(volumes: &str) -> Vec<u8> {
    let source =
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/type2-fit-interior.3mf");
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut cfg: Value = serde_json::from_slice(&data).unwrap();
            cfg["print_sequence"] = "by layer".into();
            cfg["bed_exclude_volumes"] = volumes.into();
            cfg["bed_exclude_volume_mode"] = "shared".into();
            data = serde_json::to_vec(&cfg).unwrap();
        }
        output.start_file(entry.name(), options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn verify_mixed_filament_slice(input: &[u8], name: &str, sliced: bool) {
    let root = tempfile::Builder::new()
        .prefix("exclusion-collision-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input_path = root.join(name);
    fs::write(&input_path, input).unwrap();
    let argv = vec![
        OsString::from("--debug"),
        OsString::from("0"),
        OsString::from("--slice"),
        OsString::from("1"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input_path.into_os_string(),
    ];
    let expected_status = if sliced { 0 } else { 192 };
    let expected_inventory: &[&str] = if sliced {
        &["plate_1.gcode", "result.json"]
    } else {
        &["result.json"]
    };
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(expected_status),
        "Native: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let native_out = root.join("native/cwd/out");
    assert_eq!(
        inventory(&native_out),
        expected_inventory,
        "Native: {root:?}"
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(expected_status),
        "Ares: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(inventory(&ares_out), expected_inventory, "Ares: {root:?}");
    if sliced {
        // Native enables exclusion-volume travel avoidance whenever collision
        // volumes exist (`GCode.cpp:2858`), which gates toolchange position
        // capture and synchronization (`GCode.cpp:8397-8430`) and changes wipe
        // retraction splits. That motion feature is deferred in
        // `docs/architecture/post-retraction-travel-planning.md`; mixed-filament
        // G-code parity without collision volumes stays covered by the
        // `mixed_filament_runtime` fixture witness.
        for out in [&native_out, &ares_out] {
            assert!(!fs::read(out.join("plate_1.gcode")).unwrap().is_empty());
        }
    }
    assert_eq!(
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        "result.json: {root:?}"
    );
}

fn inventory(directory: &Path) -> Vec<String> {
    let mut names = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    names.sort_unstable();
    names
}
