//! Exported slicedata thin fills retain their unsimplified geometry.
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use crate::runner::OrcaRunner;

use super::cli_slicedata_load::{case_root, normalized, run_bin};

const FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/classic-narrow-island-guard/narrow-tube.3mf");

fn cache_files(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                out.push((
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(path).unwrap(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort_by(|left, right| left.0.cmp(&right.0));
    out
}

#[test]
fn slicedata_thin_fills_stay_unsimplified() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("thin-fills-raw");
    let ares_binary = Path::new(env!("CARGO_BIN_EXE_ares"));
    let mut caches = Vec::new();
    let mut gcodes = Vec::new();
    for (side, binary) in [("native", runner.bin().as_path()), ("ares", ares_binary)] {
        let cwd = root.join(side);
        fs::create_dir_all(cwd.join("out/cache")).unwrap();
        fs::write(cwd.join("saved.3mf"), FIXTURE).unwrap();
        let output = run_bin(
            binary,
            &cwd,
            &[
                "--debug",
                "0",
                "--export-slicedata",
                "out/cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
        );
        assert!(
            output.status.success(),
            "{side} export failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        caches.push(cache_files(&cwd.join("out/cache")));
        gcodes.push(fs::read(cwd.join("out/plate_1.gcode")).unwrap());
    }
    assert_eq!(caches[1], caches[0], "exported slicedata cache differs");
    assert_eq!(
        normalized(&gcodes[1], "Ares"),
        normalized(&gcodes[0], "OrcaSlicer"),
        "G-code differs"
    );
}
