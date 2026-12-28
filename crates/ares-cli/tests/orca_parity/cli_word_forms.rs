//! Top-level command-line word handling follows `DynamicConfig::read_cli`
//! (`Config.cpp:1784-1925`): dash forms, `=`/next-word values, first wrong
//! word, empty input words, boolean `=` and the empty command line.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    cli_retained_input::normalize_generator,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const FIXTURE: &str = "tests/parity/validation/allow-mix-temp/compatible.3mf";

fn case_root(name: &str) -> PathBuf {
    let prefix = format!("cli-word-forms-{name}-");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix);
    let root = match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(dir) => builder.tempdir_in(dir),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep();
    for side in ["native", "ares"] {
        fs::create_dir(root.join(side)).unwrap();
    }
    root
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if path.extension().is_none_or(|ext| ext != "log") {
                out.insert(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn compare_case(runner: &OrcaRunner, name: &str, args: &[&str]) {
    let root = case_root(name);
    let fixture = repo_root().join(FIXTURE);
    for side in ["native", "ares"] {
        fs::copy(&fixture, root.join(side).join("saved.3mf")).unwrap();
    }
    let run = |bin: &Path, side: &str| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(root.join(side))
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(args),
        )
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{name}: Ares stderr: {}\nroot: {root:?}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "{name}: root: {root:?}");
    let native_files = files(&root.join("native"));
    let ares_files = files(&root.join("ares"));
    assert_eq!(
        ares_files.keys().collect::<Vec<_>>(),
        native_files.keys().collect::<Vec<_>>(),
        "{name}: files, root: {root:?}"
    );
    for (relative, native_bytes) in native_files {
        let ares_bytes = &ares_files[&relative];
        if relative.ends_with(".gcode") {
            let gcode = |bytes: &[u8], producer: &str| {
                normalize_generator(&String::from_utf8_lossy(bytes), producer)
            };
            assert_eq!(
                gcode(ares_bytes, "Ares"),
                gcode(&native_bytes, "OrcaSlicer"),
                "{name}: {relative}, root: {root:?}"
            );
        } else if relative.ends_with("result.json") {
            assert!(
                result_comparison_bytes(ares_bytes) == result_comparison_bytes(&native_bytes),
                "{name}: {relative}, root: {root:?}"
            );
        } else {
            assert_eq!(
                ares_bytes, &native_bytes,
                "{name}: {relative}, root: {root:?}"
            );
        }
    }
}

#[test]
fn cli_word_forms_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, args) in [
        (
            "value-after-empty-equals",
            &["--slice=", "1", "--outputdir", "out", "saved.3mf"][..],
        ),
        (
            "single-dash-split",
            &["-slice", "1", "-outputdir", "out", "saved.3mf"][..],
        ),
        (
            "single-dash-equals",
            &["-slice=1", "-outputdir=out", "saved.3mf"][..],
        ),
        (
            "outputdir-empty-equals-takes-next",
            &["--slice", "1", "--outputdir=", "out", "saved.3mf"][..],
        ),
        (
            "load-filaments-empty-next",
            &[
                "--load-filaments=",
                "",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        (
            "load-settings-empty-next",
            &[
                "--load-settings=",
                "",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        (
            "filament-colour-empty-equals-takes-next",
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--filament-colour=",
                "#FF0000",
                "saved.3mf",
            ][..],
        ),
        (
            "metadata-name-empty-equals-takes-next",
            &[
                "--metadata-name=",
                "author",
                "--metadata-value=",
                "test",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        ("info-empty-equals", &["--info=", "saved.3mf"][..]),
        (
            "outputdir-empty-equals-at-end",
            &["--slice", "1", "saved.3mf", "--outputdir="][..],
        ),
        (
            "lone-dash",
            &["--slice", "1", "--outputdir", "out", "-", "saved.3mf"][..],
        ),
        (
            "bad-value-first-then-unknown",
            &["--slice", "x", "--nonsense", "saved.3mf"][..],
        ),
        (
            "unknown-first-then-bad-value",
            &["--nonsense", "--slice", "x", "saved.3mf"][..],
        ),
        (
            "bad-value-first-then-missing-at-end",
            &["--layer-height", "abc", "saved.3mf", "--outputdir"][..],
        ),
        (
            "empty-word-input",
            &["--slice", "1", "--outputdir", "out", "", "saved.3mf"][..],
        ),
        (
            "empty-word-input-at-end",
            &["--slice", "1", "--outputdir", "out", "saved.3mf", ""][..],
        ),
        (
            "help-zero-slices",
            &[
                "--help=0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
        ),
        ("no-words", &[][..]),
        (
            "empty-slice-value-word",
            &["--slice", "", "--outputdir", "out", "saved.3mf"][..],
        ),
        (
            "boolean-empty-word-is-input",
            &["--enable-support", "", "--slice", "1", "saved.3mf"][..],
        ),
    ] {
        compare_case(&runner, name, args);
    }
}
