//! Native child pinning through the repository wrapper and conservative
//! parent-based producer identity.
#![cfg(target_os = "linux")]

use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn parse_processor_list(list: &str) -> Vec<usize> {
    let mut processors = Vec::new();
    for part in list.trim().split(',') {
        match part.split_once('-') {
            Some((first, last)) => {
                let first: usize = first.parse().unwrap();
                let last: usize = last.parse().unwrap();
                processors.extend(first..=last);
            }
            None => processors.push(part.parse().unwrap()),
        }
    }
    processors
}

fn available_processors() -> Vec<usize> {
    if let Ok(list) = fs::read_to_string("/sys/fs/cgroup/cpuset.cpus.effective") {
        return parse_processor_list(&list);
    }
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let list = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .unwrap();
    parse_processor_list(list)
}

fn processor_pair() -> (usize, usize) {
    let processors = available_processors();
    assert!(
        processors.len() > 1,
        "two permitted processors are required: {processors:?}"
    );
    let preferred = std::env::var("ORCA_REPLAY_CPU")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|processor| processors.contains(processor))
        .unwrap_or(processors[0]);
    let index = processors.iter().position(|&p| p == preferred).unwrap();
    let other = if index + 1 < processors.len() {
        processors[index + 1]
    } else {
        processors[index - 1]
    };
    assert_ne!(preferred, other);
    (preferred, other)
}

fn find_records(root: &Path, found: &mut Vec<PathBuf>) {
    if !root.is_dir() {
        return;
    }
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            find_records(&path, found);
        } else if path.file_name().and_then(|name| name.to_str()) == Some("record.json") {
            found.push(path);
        }
    }
}

#[test]
fn official_wrapper_pins_native_child_and_keeps_parent_key() {
    let (first, second) = processor_pair();
    let root = tempfile::Builder::new()
        .prefix("native-affinity-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap_or_else(|_| std::env::temp_dir()))
        .unwrap()
        .keep();
    fs::create_dir_all(root.join("app/bin")).unwrap();
    fs::create_dir_all(root.join("resources")).unwrap();
    fs::create_dir_all(root.join("home")).unwrap();
    fs::create_dir_all(root.join("libs")).unwrap();
    fs::write(root.join("resources/value"), "resource").unwrap();
    let native = root.join("app/bin/orca-slicer");
    fs::write(
        &native,
        r#"#!/bin/sh
set -eu
nproc > "$NATIVE_AFFINITY_ROOT/native-nproc"
output=
while [ "$#" -gt 0 ]; do
  case "$1" in
    --outputdir) output=$2; shift 2 ;;
    --slice) shift 2 ;;
    *) shift ;;
  esac
done
mkdir -p "$output"
printf 'fake gcode\n' > "$output/plate_1.gcode"
"#,
    )
    .unwrap();
    fs::set_permissions(&native, fs::Permissions::from_mode(0o755)).unwrap();
    let lib_cache = root.join("libs.cache");
    fs::write(&lib_cache, root.join("libs").to_str().unwrap()).unwrap();
    let output = Command::new("taskset")
        .args(["-c", &format!("{first},{second}")])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "runner::native_affinity_tests::official_wrapper_affinity_child",
            "--nocapture",
        ])
        .env("NATIVE_AFFINITY_ROOT", &root)
        .env("ARES_PARITY_ARTIFACT_ROOT", root.join("artifacts"))
        .env("ARES_ORCA_CACHE_DIR", root.join("cache"))
        .env(
            "ARES_ORCA_BIN",
            super::repo_root().join("scripts/orca-parity.sh"),
        )
        .env("ARES_ORCA_NATIVE_BIN", &native)
        .env("ARES_ORCA_RESOURCES_DIR", root.join("resources"))
        .env("ORCA_APPDIR", root.join("app"))
        .env("ORCA_LIB_CACHE", &lib_cache)
        .env("ORCA_REPLAY_CPU", first.to_string())
        .env("LC_ALL", "C")
        .env("HOME", root.join("home"))
        .env_remove("ORCA_LIB_REFRESH")
        .env_remove("ORCA_PATCHELF")
        .env_remove("ORCA_JOB_APPDIR")
        .env_remove("ORCA_REPLAY_BIN")
        .env_remove("ORCA_REPLAY_SEED")
        .env_remove("ARES_PARITY_SEEDED_REFERENCE")
        .env_remove("ARES_PARITY_PROJECT_PRESET_CATALOG")
        .env_remove("ARES_REQUIRE_ORCA")
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("running 1 test"),
        "{output:?}"
    );
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value =
        serde_json::from_slice(&fs::read(root.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["parent_parallelism"], 2, "{result}");
    assert_eq!(result["component_parallelism"], 2, "{result}");
    assert_eq!(result["context_parallelism"], 2, "{result}");
    assert_eq!(result["native_nproc"], 1, "{result}");
}

#[test]
fn official_wrapper_affinity_child() {
    let Some(root) = std::env::var_os("NATIVE_AFFINITY_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let parent_parallelism = std::thread::available_parallelism().unwrap().get();
    let runner = super::OrcaRunner::from_env().unwrap().unwrap();
    let work = root.join("work");
    fs::create_dir(&work).unwrap();
    let output = work.join("output");
    fs::create_dir(&output).unwrap();
    let input = work.join("input.3mf");
    fs::write(&input, b"input").unwrap();
    super::stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            output.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        super::stages::Stage::Slice,
        &work,
    )
    .unwrap();
    let native_nproc: usize = fs::read_to_string(root.join("native-nproc"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let mut records = Vec::new();
    find_records(&root.join("cache"), &mut records);
    assert_eq!(records.len(), 1, "{records:?}");
    let record: Value = serde_json::from_slice(&fs::read(&records[0]).unwrap()).unwrap();
    fs::write(
        root.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "parent_parallelism": parent_parallelism,
            "native_nproc": native_nproc,
            "component_parallelism": record["producer"]["receipt"]["components"]["parallelism"],
            "context_parallelism": record["context"]["parallelism"],
        }))
        .unwrap(),
    )
    .unwrap();
}
