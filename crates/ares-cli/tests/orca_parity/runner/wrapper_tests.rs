#![cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn wrapper_requires_explicit_reference_before_library_discovery() {
    let temp = tempfile::tempdir().unwrap();
    let cache = temp.path().join("cache");
    let output = Command::new("bash")
        .arg(super::repo_root().join("scripts/orca-parity.sh"))
        .arg("--help")
        .env_remove("ORCA_APPDIR")
        .env_remove("ARES_PARITY_ENV")
        .env("ORCA_LIB_CACHE", &cache)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(127));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("ORCA_APPDIR must name an explicitly selected reference"),
        "{:?}",
        output
    );
    assert!(!cache.exists());
}

#[test]
fn wrapper_executes_only_the_selected_reference_with_exact_arguments() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("reference with spaces");
    fs::create_dir_all(root.join("bin")).unwrap();
    let binary = root.join("bin/orca-slicer");
    fs::write(
        &binary,
        "#!/bin/sh\nprintf '%s\\n' \"$APPDIR\" \"$LC_ALL\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let cache = temp.path().join("cache");
    fs::write(&cache, temp.path().to_str().unwrap()).unwrap();
    let output = Command::new("bash")
        .arg(super::repo_root().join("scripts/orca-parity.sh"))
        .args(["--slice", "0", "model with spaces.3mf"])
        .env("ORCA_APPDIR", &root)
        .env("ORCA_LIB_CACHE", &cache)
        .env("ORCA_REPLAY_CPU", allowed_cpu())
        .env_remove("ORCA_LIB_REFRESH")
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\nC\n--slice\n0\nmodel with spaces.3mf\n", root.display())
    );
}

fn allowed_cpu() -> String {
    if let Ok(cpu) = std::env::var("ORCA_REPLAY_CPU") {
        return cpu;
    }
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let list = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .unwrap()
        .trim();
    list.split(',')
        .next()
        .unwrap()
        .split('-')
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn wrapper_rejects_non_numeric_replay_selector() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("reference");
    fs::create_dir_all(root.join("bin")).unwrap();
    let binary = root.join("bin/orca-slicer");
    fs::write(&binary, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let cache = temp.path().join("cache");
    fs::write(&cache, temp.path().to_str().unwrap()).unwrap();
    let output = Command::new("bash")
        .arg(super::repo_root().join("scripts/orca-parity.sh"))
        .env("ORCA_APPDIR", &root)
        .env("ORCA_LIB_CACHE", &cache)
        .env("ORCA_REPLAY_CPU", "not-a-processor")
        .env_remove("ORCA_LIB_REFRESH")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("ORCA_REPLAY_CPU must name one CPU"),
        "{output:?}"
    );
}
