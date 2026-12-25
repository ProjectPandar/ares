//! Travels around walls on support layers of belt printers.

use super::{compare_slice, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

/// `get_boundary` adds the slices of the layer below to every support layer
/// (`AvoidCrossingPerimeters.cpp:1123-1132`), on belt printers as well; the
/// normal support layer has no slices of its own.
#[test]
fn belt_support_travels_follow_the_layer_below() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-belt-support-crossing-");
    let mut argv = [
        "--debug",
        "0",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--enable-support=1",
        "--reduce-crossing-wall=1",
    ]
    .map(OsString::from)
    .to_vec();
    argv.push(
        repo_root()
            .join("tests/parity/belt-placement/ir3-v2-support-off-plain.3mf")
            .into_os_string(),
    );
    compare_slice(&runner, &root, &argv);
}
