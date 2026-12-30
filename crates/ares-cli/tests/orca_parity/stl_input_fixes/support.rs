use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

pub(super) struct Invocation {
    pub(super) native: Output,
    pub(super) ares: Output,
    pub(super) native_cwd: PathBuf,
    pub(super) ares_cwd: PathBuf,
}

pub(super) fn new_root(case: &str) -> (OrcaRunner, PathBuf) {
    let runner = OrcaRunner::from_env().unwrap().expect("ARES_ORCA_BIN");
    let root = tempfile::Builder::new()
        .prefix(&format!("stl-input-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    (runner, root)
}

pub(super) fn invoke(
    runner: &OrcaRunner,
    root: &Path,
    files: &[(&str, &[u8])],
    extra: &[&str],
    inputs: &[&str],
) -> Invocation {
    for (name, bytes) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let mut argv: Vec<OsString> = extra.iter().map(OsString::from).collect();
    argv.extend(inputs.iter().map(|name| root.join(name).into_os_string()));
    let native = run(runner.bin(), root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    Invocation {
        native,
        ares,
        native_cwd: root.join("native/cwd"),
        ares_cwd: root.join("ares/cwd"),
    }
}

pub(super) fn assert_cli_equal(case: &str, invocation: &Invocation) {
    let native = &invocation.native;
    let ares = &invocation.ares;
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit code differs for {case}: ares={:?} native={:?}\nares stderr: {}\nnative stderr: {}",
        ares.status,
        native.status,
        String::from_utf8_lossy(&ares.stderr),
        String::from_utf8_lossy(&native.stderr),
    );
    assert_eq!(ares.stderr, native.stderr, "stderr differs for {case}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs for {case}");
    let native_inventory: Vec<_> = inventory(&invocation.native_cwd)
        .into_iter()
        .filter(|entry| !entry.ends_with(".log"))
        .collect();
    let ares_inventory: Vec<_> = inventory(&invocation.ares_cwd)
        .into_iter()
        .filter(|entry| !entry.ends_with(".log"))
        .collect();
    assert_eq!(
        ares_inventory, native_inventory,
        "inventory differs for {case}"
    );
    for entry in native_inventory
        .iter()
        .filter(|entry| !entry.ends_with('/'))
    {
        let native_bytes = fs::read(invocation.native_cwd.join(entry)).unwrap();
        let ares_bytes = fs::read(invocation.ares_cwd.join(entry)).unwrap();
        if entry.ends_with("result.json") || entry.ends_with("result.stl") {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "report differs for {case}: {entry}"
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "file differs for {case}: {entry}");
        }
    }
}
