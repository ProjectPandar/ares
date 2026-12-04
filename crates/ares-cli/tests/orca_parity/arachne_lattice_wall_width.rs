use crate::{
    golden,
    runner::{OrcaRunner, application, stages},
};
use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use std::fs;

#[tokio::test]
async fn five_by_five_lattice_matches_native_wall_widths_at_036_mm_necks() {
    compare_lattice(include_bytes!(
        "../../../../tests/parity/validation/arachne-lattice-wall-width/grid-5x5-neck-0.36.3mf"
    ))
    .await;
}

#[tokio::test]
async fn five_by_five_lattice_matches_native_wall_widths_at_048_mm_necks() {
    compare_lattice(include_bytes!(
        "../../../../tests/parity/validation/arachne-lattice-wall-width/grid-5x5-neck-0.48.3mf"
    ))
    .await;
}

#[tokio::test]
async fn three_by_three_lattice_matches_native_wall_widths_at_036_mm_necks() {
    compare_lattice(include_bytes!(
        "../../../../tests/parity/validation/arachne-lattice-wall-width/grid-3x3-neck-0.36.3mf"
    ))
    .await;
}

async fn compare_lattice(project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Arachne lattice widths require Native OrcaSlicer");
        return;
    };
    let dir = runner.work_dir();
    let project_path = dir.join("input.3mf");
    let native_dir = dir.join("native");
    fs::write(&project_path, project).unwrap();
    fs::create_dir(&native_dir).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice",
            "0",
            "--outputdir",
            native_dir.to_str().unwrap(),
            project_path.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        dir,
    )
    .unwrap();

    let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let ares = application::slice_project_plate_validated(
        project,
        GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    fs::write(dir.join("ares.gcode"), &ares).unwrap();

    let native_text = std::str::from_utf8(&native).unwrap();
    for line in [
        "; wall_generator = arachne",
        "; wall_sequence = outer wall/inner wall",
        ";TYPE:Inner wall",
    ] {
        assert!(
            native_text.lines().any(|actual| actual == line),
            "missing {line}: {dir:?}"
        );
    }
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("Arachne lattice wall widths: {error}; artifacts: {dir:?}"));
}
