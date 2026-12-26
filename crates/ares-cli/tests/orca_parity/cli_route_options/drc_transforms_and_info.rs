use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

use super::support::{case_root, compare_orient_parity, compare_parity, saved_input};

const ORCA_CUBE_DRC: &str = "OrcaSlicer/resources/handy_models/OrcaCube_v2.drc";
const CUBE_EB_DRC: &str = "tests/parity/drc/cube_edgebreaker.drc";
const CUBE_AMF: &str = "tests/parity/export-stl-direct/cube.amf";

#[test]
fn drc_info_preserves_pre_centering_volume_and_transforms_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let orca_cube = saved_input(ORCA_CUBE_DRC);

    compare_parity(
        &runner,
        "drc-info-pre-center-volume",
        (&["--info"], &[]),
        std::slice::from_ref(&orca_cube),
        0,
    );
    compare_parity(
        &runner,
        "drc-info-transforms",
        (
            &["--info"],
            &[
                "--rotate",
                "45",
                "--rotate-x",
                "90",
                "--scale",
                "2",
                "--ensure-on-bed",
            ],
        ),
        std::slice::from_ref(&orca_cube),
        0,
    );
    compare_orient_parity(
        &runner,
        "drc-info-orient",
        (&["--info"], &["--orient", "1"]),
        std::slice::from_ref(&orca_cube),
        0,
    );
}

#[test]
fn drc_and_amf_ensure_on_bed_export_stl_and_slice_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let orca_cube = saved_input(ORCA_CUBE_DRC);
    let cube_eb = saved_input(CUBE_EB_DRC);
    let cube_amf = saved_input(CUBE_AMF);

    compare_parity(
        &runner,
        "drc-export-stl-ensure-on-bed",
        (
            &["--export-stl", "--outputdir", "out"],
            &[
                "--rotate",
                "45",
                "--rotate-x",
                "90",
                "--scale",
                "1.5",
                "--ensure-on-bed",
            ],
        ),
        std::slice::from_ref(&orca_cube),
        0,
    );
    compare_parity(
        &runner,
        "amf-export-stl-ensure-on-bed",
        (
            &["--export-stl", "--outputdir", "out"],
            &["--ensure-on-bed"],
        ),
        std::slice::from_ref(&cube_amf),
        0,
    );

    let preset_root = case_root("drc-slice-presets");
    let presets = preset_files(&preset_root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    compare_parity(
        &runner,
        "drc-slice0-rotate-y-ensure-on-bed",
        (
            &["--slice", "0", "--outputdir", "out"],
            &[
                "--load-settings",
                &settings,
                "--load-filaments",
                &filaments,
                "--rotate-y",
                "30",
                "--ensure-on-bed",
            ],
        ),
        std::slice::from_ref(&cube_eb),
        156,
    );
}
