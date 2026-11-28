#![cfg(target_os = "linux")]

use std::{env, fs, process::Command};

use crate::{
    artifacts,
    golden::compare_ordered_bytes_generator_only,
    load_settings_cli::preset_files,
    runner::{OrcaRunner, application::cli_command, repo_root, stages},
};

#[test]
fn slices_project_with_a_densely_tessellated_component() {
    slice_project("dense");
}

#[test]
fn slices_project_with_a_large_zip_model_entry() {
    slice_project("large");
}

fn slice_project(size: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("project-mesh-{size}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = root.join("finely-tessellated-tile.3mf");
    let fixture = Command::new(env::var_os("ARES_PYTHON_BIN").expect("missing ARES_PYTHON_BIN"))
        .arg("-I")
        .arg(repo_root().join("tests/parity/large-project-mesh/prepare.py"))
        .arg(size)
        .arg(&project)
        .output()
        .unwrap();
    fs::write(root.join("prepare.stdout"), &fixture.stdout).unwrap();
    fs::write(root.join("prepare.stderr"), &fixture.stderr).unwrap();
    assert!(fixture.status.success(), "fixture generation: {root:?}");

    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    let shared = [
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--orient",
        "0",
    ];
    let native = root.join("native");
    fs::create_dir(&native).unwrap();
    stages::run_live(
        runner.bin(),
        shared
            .into_iter()
            .chain([
                "--arrange",
                "0",
                "--slice",
                "1",
                "--outputdir",
                native.to_str().unwrap(),
                project.to_str().unwrap(),
            ])
            .map(str::to_owned),
        stages::Stage::Slice,
        &root,
    )
    .unwrap();
    let expected = fs::read(native.join("plate_1.gcode")).unwrap();
    let gcode = root.join("ares.gcode");
    let actual = cli_command()
        .current_dir(&root)
        .arg("slice")
        .args(shared)
        .arg("-o")
        .arg(&gcode)
        .arg(&project)
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), &actual.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &actual.stderr).unwrap();
    assert!(
        actual.status.success(),
        "{root:?}: {}",
        String::from_utf8_lossy(&actual.stderr),
    );
    compare_ordered_bytes_generator_only(&expected, &fs::read(gcode).unwrap())
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}
