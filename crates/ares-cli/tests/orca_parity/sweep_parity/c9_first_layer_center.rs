use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn c9_first_layer_center_uses_support_only_bed_coverage() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-c9-first-layer-center-");
    let presets = preset_files(&root, "BBL", "Bambu Lab A1 mini 0.2 nozzle");
    let model = repo_root().join("OrcaSlicer/resources/profiles/Voron/Voron_250_build_plate.stl");
    let settings = format!("{};{}", presets[0], presets[1]);
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        "--enable-support=1".into(),
        "--support-type=tree(auto)".into(),
        "--brim-width=5".into(),
        "--scale".into(),
        "0.264".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
