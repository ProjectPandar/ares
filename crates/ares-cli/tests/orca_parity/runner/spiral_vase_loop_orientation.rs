use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use std::io::{Cursor, Write};

const SPIRAL_ARACHNE: &[u8] =
    include_bytes!("../../../../../tests/parity/arachne-alternate-extra-wall/spiral-off.3mf");
const CLASSIC_CYLINDERS: &[u8] = include_bytes!(
    "../../../../../tests/parity/gyroid-standard-boundary-waves/paired-cylinders.3mf"
);

fn patched_project(project: &[u8], overrides: &[(&str, serde_json::Value)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            let mut config: serde_json::Value = serde_json::from_reader(entry).unwrap();
            for (key, value) in overrides {
                config[*key] = value.clone();
            }
            output
                .write_all(&serde_json::to_vec(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn spiral_mode_ccw_with_overhang_reverse_keeps_ccw_contour() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        SPIRAL_ARACHNE,
        &[
            ("spiral_mode", "1".into()),
            ("wall_direction", "ccw".into()),
            ("overhang_reverse", "1".into()),
            ("overhang_reverse_threshold", "25%".into()),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "spiral-orient-ccw-ovh-rev-");
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn spiral_mode_cw_with_overhang_reverse_keeps_cw_contour() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        SPIRAL_ARACHNE,
        &[
            ("spiral_mode", "1".into()),
            ("wall_direction", "cw".into()),
            ("overhang_reverse", "1".into()),
            ("overhang_reverse_threshold", "25%".into()),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "spiral-orient-cw-ovh-rev-");
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn spiral_mode_classic_with_overhang_reverse_keeps_contour_winding() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        CLASSIC_CYLINDERS,
        &[
            ("spiral_mode", "1".into()),
            ("wall_loops", "1".into()),
            ("top_shell_layers", "0".into()),
            ("sparse_infill_density", "0%".into()),
            ("detect_overhang_wall", "0".into()),
            ("overhang_reverse", "1".into()),
            ("enable_arc_fitting", "disabled".into()),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "spiral-orient-classic-ovh-rev-");
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn spiral_mode_cw_skirt_follows_wall_direction() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        SPIRAL_ARACHNE,
        &[
            ("spiral_mode", "1".into()),
            ("wall_direction", "cw".into()),
            ("skirt_loops", "2".into()),
            ("skirt_height", "1".into()),
            ("overhang_reverse", "0".into()),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "spiral-orient-cw-skirt-");
    assert!(case.native.contains(";TYPE:Skirt\n"));
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

#[test]
fn spiral_mode_cw_outer_brim_follows_wall_direction() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_project(
        SPIRAL_ARACHNE,
        &[
            ("spiral_mode", "1".into()),
            ("wall_direction", "cw".into()),
            ("brim_type", "outer_only".into()),
            ("brim_width", "3".into()),
            ("overhang_reverse", "0".into()),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "spiral-orient-cw-brim-");
    assert!(case.native.contains(";TYPE:Brim\n"));
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}
