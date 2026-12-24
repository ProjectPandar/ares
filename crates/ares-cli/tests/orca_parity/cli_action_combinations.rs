#![cfg(target_os = "linux")]

#[path = "cli_action_combinations/compare.rs"]
pub(crate) mod compare;
#[path = "cli_action_combinations/pipe.rs"]
mod pipe;
#[path = "cli_action_combinations/rework.rs"]
pub(crate) mod rework;
#[path = "cli_action_combinations/same_names.rs"]
mod same_names;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes};

const ACTIONS: [(&str, &[&str]); 11] = [
    ("slice", &["--slice", "1"]),
    ("info", &["--info"]),
    ("export_stl", &["--export-stl"]),
    ("export_stls", &["--export-stls", "out/stls"]),
    ("export_3mf", &["--export-3mf", "x.3mf"]),
    ("export_settings", &["--export-settings", "out/s.json"]),
    ("export_slicedata", &["--export-slicedata", "out/cache"]),
    ("load_slicedata", &["--load-slicedata", "out/cache"]),
    ("inspect_mesh", &["--inspect-mesh"]),
    ("help", &["--help"]),
    ("uptodate", &["--uptodate"]),
];

fn artifact_root() -> PathBuf {
    let mut builder = tempfile::Builder::new();
    builder.prefix("cli-action-combinations-");
    match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(dir) => builder.tempdir_in(dir),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep()
}

fn inventory(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
                continue;
            }
            let name = path.strip_prefix(root).unwrap().to_string_lossy();
            if name.starts_with("tmp/") || name.ends_with(".log") {
                continue;
            }
            out.insert(name.into_owned(), fs::read(&path).unwrap());
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn prepare_fixture(root: &Path, fixture: &str) -> Vec<String> {
    fs::create_dir_all(root.join("input")).unwrap();
    let repo = crate::runner::repo_root();
    let presets = [
        repo.join("tests/parity/cli-explicit-machine-limits/machine.json"),
        repo.join("tests/parity/cli-explicit-machine-limits/process.json"),
    ];
    let filament = repo.join("tests/parity/cli-explicit-machine-limits/filament.json");
    let input = if fixture == "stl" {
        let path = root.join("input/cube10.stl");
        fs::copy(repo.join("tests/parity/cube10.stl"), &path).unwrap();
        path
    } else {
        let path = root.join("input/saved.3mf");
        fs::copy(
            repo.join("tests/parity/interface-shells/two-region-prism.3mf"),
            &path,
        )
        .unwrap();
        path
    };
    let mut tail = Vec::new();
    if fixture == "stl" {
        tail.push("--load-settings".into());
        tail.push(format!("{};{}", presets[0].display(), presets[1].display()));
        tail.push("--load-filaments".into());
        tail.push(filament.display().to_string());
    }
    tail.push(input.display().to_string());
    tail
}

type RunResult = (Option<i32>, Vec<u8>, Vec<u8>, BTreeMap<String, Vec<u8>>);

fn run(bin: &Path, cwd: &Path, args: &[String]) -> RunResult {
    fs::create_dir_all(cwd.join("out/cache")).unwrap();
    fs::create_dir_all(cwd.join("tmp")).unwrap();
    let result = Command::new(bin)
        .current_dir(cwd)
        .env("TMPDIR", cwd.join("tmp"))
        .env("LC_ALL", "C")
        .args(args)
        .output()
        .unwrap();
    (
        result.status.code(),
        result.stdout,
        result.stderr,
        inventory(cwd),
    )
}

fn compare_file(name: &str, native: &[u8], ares: &[u8]) -> Result<(), String> {
    if name.ends_with("result.json") {
        if result_comparison_bytes(native) != result_comparison_bytes(ares) {
            return Err(format!("result.json differs: {name}"));
        }
    } else if name.ends_with(".gcode") {
        let native = normalize_generator(&String::from_utf8_lossy(native), "OrcaSlicer");
        let ares = normalize_generator(&String::from_utf8_lossy(ares), "Ares");
        if native != ares {
            return Err(format!("gcode differs: {name}"));
        }
    } else if name.ends_with(".stl") && native != ares {
        return Err(format!("stl differs: {name}"));
    }
    Ok(())
}

fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}

fn position(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window == needle)
}

fn compare_stdout(
    fixture: &str,
    actions: &[&str],
    native: &[u8],
    ares: &[u8],
) -> Result<(), String> {
    if actions.contains(&"help") && contains(native, b"Usage") {
        if !contains(ares, b"Usage") {
            return Err("help output missing".into());
        }
        if actions.contains(&"info") {
            let native_order = position(native, b"size_x").zip(position(native, b"Usage"));
            let ares_order = position(ares, b"size_x").zip(position(ares, b"Usage"));
            if native_order.map(|(a, b)| a < b) != ares_order.map(|(a, b)| a < b) {
                return Err("info/help order differs".into());
            }
        }
        return Ok(());
    }
    if fixture == "saved" && actions.contains(&"info") && actions.contains(&"slice") {
        // TODO 346 (W24): saved 3MF info output on slice routes is separate.
        return Ok(());
    }
    if native != ares {
        return Err(format!(
            "stdout differs: native={:?} ares={:?}",
            String::from_utf8_lossy(native),
            String::from_utf8_lossy(ares)
        ));
    }
    Ok(())
}

fn compare_case(
    root: &Path,
    (native_bin, ares_bin): (&Path, &Path),
    fixture: &str,
    actions: &[&str],
    tail: &[String],
) -> Result<(), String> {
    let mut args: Vec<String> = ["--debug", "0", "--outputdir", "out"]
        .into_iter()
        .map(String::from)
        .collect();
    for name in actions {
        let tokens = ACTIONS.iter().find(|(key, _)| key == name).unwrap().1;
        args.extend(tokens.iter().map(|token| token.to_string()));
    }
    args.extend(tail.iter().cloned());
    let native = run(native_bin, &root.join("native/cwd"), &args);
    let ares = run(ares_bin, &root.join("ares/cwd"), &args);
    if native.0 != ares.0 {
        return Err(format!(
            "exit native={:?} ares={:?} stderr={}",
            native.0,
            ares.0,
            String::from_utf8_lossy(&ares.2)
        ));
    }
    if native.2 != ares.2 {
        return Err(format!(
            "stderr differs: native={:?} ares={:?}",
            String::from_utf8_lossy(&native.2),
            String::from_utf8_lossy(&ares.2)
        ));
    }
    compare_stdout(fixture, actions, &native.1, &ares.1)?;
    if native.3.keys().collect::<Vec<_>>() != ares.3.keys().collect::<Vec<_>>() {
        return Err(format!(
            "files differ: native={:?} ares={:?}",
            native.3.keys().collect::<Vec<_>>(),
            ares.3.keys().collect::<Vec<_>>()
        ));
    }
    for (name, native_bytes) in &native.3 {
        if name.ends_with(".3mf") || (name.ends_with(".json") && !name.ends_with("result.json")) {
            continue;
        }
        compare_file(name, native_bytes, &ares.3[name])?;
    }
    Ok(())
}

fn matrix(fixture: &str) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    let root = artifact_root();
    let tail = prepare_fixture(&root, fixture);
    let names: Vec<&str> = ACTIONS.iter().map(|(name, _)| *name).collect();
    let mut cases: Vec<Vec<&str>> = names.iter().map(|name| vec![*name]).collect();
    for first in &names {
        for second in &names {
            if first != second {
                cases.push(vec![*first, *second]);
            }
        }
    }
    let mut failures = Vec::new();
    for actions in cases {
        let label = format!("{fixture}: {}", actions.join(" + "));
        let native_dir = root.join("native/cwd");
        let ares_dir = root.join("ares/cwd");
        let _ = fs::remove_dir_all(&native_dir);
        let _ = fs::remove_dir_all(&ares_dir);
        if let Err(error) = compare_case(&root, (runner.bin(), ares), fixture, &actions, &tail) {
            failures.push(format!("{label}: {error}"));
        }
    }
    let _ = fs::remove_dir_all(&root);
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn all_action_pairs_on_stl_match_native() {
    matrix("stl");
}

#[test]
fn all_action_pairs_on_saved_3mf_match_native() {
    matrix("saved");
}
