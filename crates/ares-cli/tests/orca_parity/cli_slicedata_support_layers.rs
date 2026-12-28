//! Wipe-tower synthetic support layers are exported with slicedata
//! (`Print.cpp:5257-5289`, `Print.cpp:6708-6798`).
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::runner::{OrcaRunner, repo_root};

use super::cli_slicedata_load::{case_root, run_bin};

const FIXTURES: &[&str] = &[
    "tests/parity/saved-painted/pdiffer.3mf",
    "tests/parity/saved-fuzzy-painted/fuzzdiffer.3mf",
    "tests/parity/saved-precise-seam-volumes/painted-blocked.3mf",
    "tests/parity/saved-seam-painted/seamdiffer.3mf",
];

fn json_objects(root: &Path) -> BTreeMap<String, Value> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Value>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.insert(
                    name,
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn support_layers(objects: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    objects
        .iter()
        .map(|(name, object)| (name.clone(), object["support_layers"].clone()))
        .collect()
}

fn export(bin: &Path, cwd: &Path, fixture: &Path) -> BTreeMap<String, Value> {
    fs::create_dir_all(cwd.join("out/cache")).unwrap();
    fs::write(cwd.join("input.3mf"), fs::read(fixture).unwrap()).unwrap();
    let output = run_bin(
        bin,
        cwd,
        &[
            "--debug",
            "0",
            "--export-slicedata",
            "out/cache",
            "--slice",
            "0",
            "--outputdir",
            "out",
            "input.3mf",
        ],
    );
    assert!(
        output.status.success(),
        "export failed at {cwd:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    json_objects(&cwd.join("out/cache"))
}

fn witness_path(index: usize) -> PathBuf {
    repo_root().join(FIXTURES[index])
}

#[test]
fn slicedata_exports_wipe_tower_support_layers() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for index in 0..FIXTURES.len() {
        let root = case_root(&format!("support-layers-{index}"));
        let fixture = witness_path(index);
        let native = export(runner.bin(), &root.join("native"), &fixture);
        let ares = export(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &root.join("ares"),
            &fixture,
        );
        assert_eq!(
            support_layers(&ares),
            support_layers(&native),
            "support_layers differ for {fixture:?}"
        );
    }
}
