use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn c1_tower_fit_uses_prepared_flush_matrix() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c1-tower-fit-flush-");
    let presets = preset_files(&root, "Creality", "Creality Ender-3 V2 0.4 nozzle");
    let model = repo_root().join("tests/parity/counterbore-partiallybridge/straight-hole.stl");
    let settings = format!("{};{}", presets[0], presets[1]);
    let filaments = format!("{};{};{}", presets[2], presets[2], presets[2]);
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filaments.into(),
        "--outer-wall-filament-id=2".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
