use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

#[test]
fn by_object_pressure_equalizer_flushes_between_objects() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("by-object-pressure-equalizer-");
    let model =
        repo_root().join("tests/parity/byobject-perobject-multi-copy-brim/perobject-brim.3mf");
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--max-volumetric-extrusion-rate-slope=200".into(),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
