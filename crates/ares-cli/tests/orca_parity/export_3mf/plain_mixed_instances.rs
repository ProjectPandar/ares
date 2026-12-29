use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use md5::{Digest, Md5};

use super::super::compare_archive_members;
use super::archive_members;
use crate::OrcaRunner;
use crate::load_settings_cli::banner_normalized;
use crate::runner::repo_root;

const PROJECTS: [&str; 2] = [
    "tests/parity/three-mf-geometry-import/bambu-future-format.3mf",
    "tests/parity/three-mf-geometry-import/bambu-versioned-components.3mf",
];

#[test]
fn mixed_bbl_multi_instance_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("mixed-bbl-instances");
    let ares_bin = PathBuf::from(env!("CARGO_BIN_EXE_ares"));
    for (index, project) in PROJECTS.iter().enumerate() {
        let case = root.join(index.to_string());
        let argv: Vec<OsString> = [
            "--debug",
            "0",
            "--export-3mf",
            "export.3mf",
            "in.3mf",
            "extra.stl",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        for (engine, bin) in [
            ("native", runner.bin().as_path()),
            ("ares", ares_bin.as_path()),
        ] {
            let cwd = case.join("cwd");
            fs::create_dir_all(&cwd).unwrap();
            fs::copy(repo_root().join(project), cwd.join("in.3mf")).unwrap();
            fs::copy(
                repo_root().join("tests/parity/cli-info/cube10-flipped.stl"),
                cwd.join("extra.stl"),
            )
            .unwrap();
            let output = crate::case_support::cli_no_check::run(bin, &case, engine, &argv);
            assert!(
                output.status.success(),
                "{engine} failed for {project}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let native = case.join("native/cwd/export.3mf");
        let ares = case.join("ares/cwd/export.3mf");
        compare_archive_members(
            &normalized_archive(&native),
            &normalized_archive(&ares),
            &ares,
        );
    }
}

fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| banner_normalized(bytes))
        .unwrap();
    let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
    for (name, bytes) in &mut members {
        if name.ends_with(".gcode") {
            *bytes = gcode.clone();
        } else if name.ends_with(".gcode.md5") {
            *bytes = digest.clone();
        }
    }
    members
}
