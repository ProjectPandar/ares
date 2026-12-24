use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn b4_medial_axis_invalid_diagram_retries_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = super::temp_root("sweep-b4-medial-axis-");
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json");
    let process = repo_root().join("tests/parity/sweep-parity/t056_process.json");
    let filament = profiles.join("Elegoo/filament/ECC/Elegoo PLA @ECC.json");
    let model = repo_root().join(
        "OrcaSlicer/tests/data/texture_import/two_color_sphere/test_two_color_sphere_textured.obj",
    );
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--debug".into(),
        "0".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.display().to_string().into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    super::compare_slice(&runner, &root, &argv);
}
