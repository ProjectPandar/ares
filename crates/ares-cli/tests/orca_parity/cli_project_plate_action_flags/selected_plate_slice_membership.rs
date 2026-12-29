use std::{ffi::OsString, fs, path::Path};

use md5::{Digest, Md5};

use super::root;
use crate::{
    case_support::{
        cli_no_check::{inventory, run},
        export_3mf::{archive_members, compare_archive_members},
    },
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const CASES: &[(&str, &str, &str, &str)] = &[
    (
        "object-layer-profiles/modifier.3mf",
        "modifier",
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    ),
    (
        "object-layer-profiles/seam-painted.3mf",
        "seam-painted",
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    ),
    (
        "object-layer-profiles/layer-ranges.3mf",
        "layer-ranges",
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    ),
    (
        "object-layer-profiles/selected-plate.3mf",
        "selected-plate",
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    ),
    (
        "object-layer-profiles/selected-plate-absent.3mf",
        "selected-plate-absent",
        "Creality",
        "Creality Ender-3 0.4 nozzle",
    ),
    (
        "planar-cut/distribute-three-objects-two-plates.3mf",
        "distribute",
        "Snapmaker",
        "Snapmaker U1 (0.4 nozzle)",
    ),
    (
        "planar-cut/align-cross-plate-two-objects.3mf",
        "cross-plate",
        "Snapmaker",
        "Snapmaker U1 (0.4 nozzle)",
    ),
    (
        "saved-many-plates/across-plate-border.3mf",
        "across-plate-border",
        "Anycubic",
        "Anycubic Kobra 3 0.4 nozzle",
    ),
];

#[test]
fn selected_plate_slice_prints_only_that_plate_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for &(fixture, tag, _, _) in CASES {
        for plate in ["1", "2"] {
            compare(&runner, tag, (fixture, plate), &[], &[]);
        }
    }
}

#[test]
fn selected_plate_slice_with_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for &(fixture, tag, _, _) in CASES {
        for plate in ["1", "2"] {
            compare(
                &runner,
                &format!("{tag}-export"),
                (fixture, plate),
                &["--export-3mf", "export.3mf"],
                &[],
            );
        }
    }
}

#[test]
fn selected_plate_slice_with_loaded_presets_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for &(fixture, tag, vendor, printer) in CASES {
        for plate in ["1", "2"] {
            compare(
                &runner,
                &format!("{tag}-presets"),
                (fixture, plate),
                &[],
                &[vendor, printer],
            );
        }
    }
}

fn compare(
    runner: &OrcaRunner,
    tag: &str,
    (fixture, plate): (&str, &str),
    flags: &[&str],
    presets: &[&str],
) {
    let root = root(&format!("selected-plate-slice-{tag}-{plate}-"));
    let input = root.join("project.3mf");
    fs::copy(repo_root().join("tests/parity").join(fixture), &input).unwrap();
    let mut args: Vec<String> = vec![
        "--slice".into(),
        plate.into(),
        "--outputdir".into(),
        "out".into(),
    ];
    if let [vendor, printer] = presets {
        let files = crate::load_settings_cli::preset_files(&root, vendor, printer);
        args.extend([
            "--load-settings".into(),
            format!("{};{}", files[0], files[1]),
        ]);
        args.extend(["--load-filaments".into(), files[2..].join(";")]);
    }
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    args.push(input.to_str().unwrap().to_owned());
    let argv: Vec<OsString> = args.into_iter().map(OsString::from).collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{root:?}: native {:?} {} ares {}",
        native.status.code(),
        String::from_utf8_lossy(&native.stderr),
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let mut native_inventory = inventory(&native_cwd);
    native_inventory.retain(|name| name != "00000.log");
    let mut ares_inventory = inventory(&ares_cwd);
    ares_inventory.retain(|name| name != "00000.log");
    assert_eq!(ares_inventory, native_inventory, "{root:?}");
    let other = if plate == "1" { "2" } else { "1" };
    assert!(
        !native_inventory.contains(&format!("out/plate_{other}.gcode")),
        "{root:?}"
    );
    if native.status.code() == Some(0) {
        assert!(
            native_inventory.contains(&format!("out/plate_{plate}.gcode")),
            "{root:?}"
        );
    } else {
        assert!(
            !native_inventory.iter().any(|name| name.ends_with(".gcode")),
            "{root:?}"
        );
    }
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
    for name in &native_inventory {
        if name.ends_with(".gcode") {
            compare_ordered_bytes_generator_only(
                &fs::read(native_cwd.join(name)).unwrap(),
                &fs::read(ares_cwd.join(name)).unwrap(),
            )
            .unwrap_or_else(|error| panic!("{name} differs in {root:?}: {error}"));
        } else if name.ends_with(".3mf") {
            let ares_3mf = ares_cwd.join(name);
            compare_archive_members(
                &normalized_archive(&native_cwd.join(name)),
                &normalized_archive(&ares_3mf),
                &ares_3mf,
            );
        }
    }
}

fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| {
            bytes
                .split_inclusive(|byte| *byte == b'\n')
                .filter(|line| !line.starts_with(b"; generated by "))
                .flatten()
                .copied()
                .collect::<Vec<_>>()
        })
        .unwrap();
    let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
    for (name, bytes) in &mut members {
        if name.ends_with(".gcode") {
            *bytes = gcode.clone();
        } else if name.ends_with(".gcode.md5") {
            *bytes = digest.clone();
        }
    }
    members
}
