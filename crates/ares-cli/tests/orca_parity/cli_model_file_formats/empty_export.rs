use std::fs;

use crate::runner::{OrcaRunner, repo_root};

use super::support::{assert_cli_equal, invoke, new_root, presets};

const NOMESH: &[u8] = include_bytes!("../fixtures/nomesh.amf");
const ONE: &[u8] = include_bytes!("../fixtures/one.amf");

fn invoke_ender3(
    runner: &OrcaRunner,
    case: &str,
    files: &[(&str, &[u8])],
    inputs: &[&str],
    route: &[&str],
) -> super::support::Invocation {
    let root = new_root(case);
    let presets = presets(&root, "presets", "Creality", "Creality Ender-3 0.4 nozzle");
    let mut arguments = vec![
        "--load-settings",
        presets.settings.as_str(),
        "--load-filaments",
        presets.filaments.as_str(),
        "--outputdir",
        "out",
    ];
    arguments.extend_from_slice(route);
    invoke(runner, &root, files, &arguments, inputs)
}

#[test]
fn unsliced_export_3mf_plate_failures_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let drc = fs::read(
        repo_root().join("OrcaSlicer/resources/calib/temperature_tower/temperature_tower.drc"),
    )
    .unwrap();
    for (name, file, bytes, route) in [
        (
            "nomesh-slice0x",
            "mesh.amf",
            NOMESH,
            &["--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
        (
            "nomesh-arr",
            "mesh.amf",
            NOMESH,
            &["--arrange", "1", "--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
        (
            "drc-slice0x",
            "tower.drc",
            drc.as_slice(),
            &["--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
        (
            "drc-arr",
            "tower.drc",
            drc.as_slice(),
            &["--arrange", "1", "--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
    ] {
        let invocation = invoke_ender3(&runner, name, &[(file, bytes)], &[file], route);
        assert_eq!(invocation.native.status.code(), Some(206), "{name}");
        assert_cli_equal(name, &invocation);
    }
    let invocation = invoke_ender3(
        &runner,
        "drc-one-arr",
        &[("tower.drc", &drc), ("one.amf", ONE)],
        &["tower.drc", "one.amf"],
        &["--arrange", "1", "--slice", "0", "--export-3mf", "o.3mf"],
    );
    assert_eq!(invocation.native.status.code(), Some(206));
    assert_cli_equal("drc-one-arr", &invocation);
}

#[test]
fn empty_amf_export_stl_matches_native_success() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let invocation = invoke_ender3(
        &runner,
        "nomesh-stl",
        &[("mesh.amf", NOMESH)],
        &["mesh.amf"],
        &["--export-stl"],
    );
    assert!(
        invocation.native.status.success(),
        "{}",
        String::from_utf8_lossy(&invocation.native.stderr)
    );
    assert_cli_equal("nomesh-stl", &invocation);
}

#[test]
fn empty_amf_assemble_slice_matches_native_plate_gate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let invocation = invoke_ender3(
        &runner,
        "nomesh-assemble",
        &[("mesh.amf", NOMESH)],
        &["mesh.amf"],
        &["--assemble", "--slice", "1"],
    );
    assert_eq!(invocation.native.status.code(), Some(206));
    assert_cli_equal("nomesh-assemble", &invocation);
}
