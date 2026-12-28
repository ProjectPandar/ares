//! `AvoidCrossingPerimeters.cpp:738-759`: a travel touching a boundary counts
//! as a crossing, so belt-collinear travels keep the detour vertices.
//!
//! Fixture `collinear-travel.3mf`: two objects on a belt printer without per-object keys,
//! so the support-layer collinear travel is the only difference.

use std::{fs, path::Path, path::PathBuf};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

#[test]
fn belt_reduce_crossing_wall_collinear_travel_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/belt-avoid-crossing/collinear-travel.3mf"
    ));
}

/// The islands reuse the boundary built for the support of the same layer
/// (`GCode.cpp:7632, 7705`), which holds no slices of the support layer itself.
#[test]
fn normal_support_boundary_reused_by_object_islands_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/belt-placement/ir3-v2-multipart-default-support.3mf"
    ));
}

/// Slim tree layers do carry slices (`TreeSupport.cpp:2598-2601`).
#[test]
fn slim_tree_support_boundary_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/organic-vertical-enforcer/slim.3mf"
    ));
}

#[test]
fn raft_with_support_boundary_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/support-contact-overlap/x1c-two-layer-raft.3mf"
    ));
}

#[test]
fn per_object_skirt_uses_external_boundary_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/per-object-skirt-brim-types/outer-only.3mf"
    ));
}

/// A single-region layer keeps its `Layer::lslices` hole/notch geometry for
/// `get_boundary`; uniting those slices again changes the detour contour.
#[test]
fn aligned_template_single_region_boundary_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/aligned-template-identity/aligned-global45-local45.3mf"
    ));
}

/// The layer-start wipe-tower travel reuses the previous layer's cached
/// boundary until `init_layer` runs in the instance loop.
#[test]
fn layer_start_travel_reuses_previous_layer_boundary_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/summary/wipe-tower.3mf"
    ));
}

#[test]
fn belt_negative_volume_safe_zone_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/belt-placement/ir3-v2-negative-volume.3mf"
    ));
}

#[test]
fn belt_two_negative_volumes_safe_zone_matches_native() {
    matches_native(include_bytes!(
        "../../../../tests/parity/belt-placement/ir3-v2-two-negative-volumes.3mf"
    ));
}

fn matches_native(input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("avoid-crossing-collinear-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let run = |bin: &Path, engine: &str| -> PathBuf {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        let _ = crate::case_support::invoke_cli(
            bin,
            &cwd,
            &[
                "--debug",
                "0",
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--reduce-crossing-wall=1",
                "input.3mf",
            ],
        );
        cwd
    };
    let native_cwd = run(runner.bin(), "native");
    let ares_cwd = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(
        fs::read(root.join("ares/exit")).unwrap(),
        fs::read(root.join("native/exit")).unwrap(),
        "exit code differs: {root:?}"
    );
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel} differs: {root:?}"
        );
    }
    assert_eq!(
        crate::case_support::cli_inventory(&ares_cwd),
        crate::case_support::cli_inventory(&native_cwd),
        "inventory differs: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
    let native = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("whole G-code differs: {error}: {root:?}"));
}
