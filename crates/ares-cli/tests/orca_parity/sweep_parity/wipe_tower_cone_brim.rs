use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

/// `WipeTower2::generate_support_cone_wall` scales cone wall vertices with
/// `Point::new_scale` (`WipeTower2.cpp:2730-2732`), keeping brim offsets
/// aligned with Native.
#[test]
fn wipe_tower_cone_brim_scales_polygon_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-wipe-tower-cone-brim-");
    let project = repo_root().join("tests/parity/auto-brim-object-adhesion/auto_brim-petg.3mf");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--enable-prime-tower=1".into(),
        "--wipe-tower-wall-type=cone".into(),
        "--wipe-tower-cone-angle=15".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    compare_slice(&runner, &root, &argv);
}
