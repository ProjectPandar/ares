use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::archive_compare::{archive_members, normalize_gcode};

use crate::{
    artifacts,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

pub(super) const SAVED_PRISM: &str = "tests/parity/interface-shells/two-region-prism.3mf";
pub(super) const SAVED_TWO_OBJ: &str = "tests/parity/bbl-layer-object-labels/two-object.3mf";

pub(super) const CUBE_STL: &str = "\
solid cube
facet normal 0 0 -1
outer loop
vertex 0 0 0
vertex 20 20 0
vertex 20 0 0
endloop
endfacet
facet normal 0 0 -1
outer loop
vertex 0 0 0
vertex 0 20 0
vertex 20 20 0
endloop
endfacet
facet normal 0 0 1
outer loop
vertex 0 0 20
vertex 20 0 20
vertex 20 20 20
endloop
endfacet
facet normal 0 0 1
outer loop
vertex 0 0 20
vertex 20 20 20
vertex 0 20 20
endloop
endfacet
facet normal 0 -1 0
outer loop
vertex 0 0 0
vertex 20 0 0
vertex 20 0 20
endloop
endfacet
facet normal 0 -1 0
outer loop
vertex 0 0 0
vertex 20 0 20
vertex 0 0 20
endloop
endfacet
facet normal 1 0 0
outer loop
vertex 20 0 0
vertex 20 20 0
vertex 20 20 20
endloop
endfacet
facet normal 1 0 0
outer loop
vertex 20 0 0
vertex 20 20 20
vertex 20 0 20
endloop
endfacet
facet normal 0 1 0
outer loop
vertex 20 20 0
vertex 0 20 0
vertex 0 20 20
endloop
endfacet
facet normal 0 1 0
outer loop
vertex 20 20 0
vertex 0 20 20
vertex 20 20 20
endloop
endfacet
facet normal -1 0 0
outer loop
vertex 0 20 0
vertex 0 0 0
vertex 0 0 20
endloop
endfacet
facet normal -1 0 0
outer loop
vertex 0 20 0
vertex 0 0 20
vertex 0 20 20
endloop
endfacet
endsolid cube
";

pub(super) fn case_root(name: &str) -> PathBuf {
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-route-options-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    for side in ["native", "ares"] {
        fs::create_dir_all(root.join(side).join("out")).unwrap();
    }
    root
}

pub(super) fn saved_input(rel: &str) -> PathBuf {
    repo_root().join(rel)
}

pub(super) fn write_plain_3mf(root: &Path, src_rel: &str) -> PathBuf {
    let bytes = fs::read(saved_input(src_rel)).unwrap();
    let mut reader = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        let opts = SimpleFileOptions::default();
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            if name.starts_with("Metadata/") {
                continue;
            }
            writer.start_file(name, opts).unwrap();
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).unwrap();
            writer.write_all(&buf).unwrap();
        }
        writer.finish().unwrap();
    }
    let path = root.join("plain.3mf");
    fs::write(&path, out).unwrap();
    path
}

pub(super) fn write_cube_stl(root: &Path) -> PathBuf {
    let path = root.join("cube.stl");
    fs::write(&path, CUBE_STL).unwrap();
    path
}

pub(super) fn write_modified_settings_3mf(
    root: &Path,
    filename: &str,
    src_rel: &str,
    mutate: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> PathBuf {
    let bytes = fs::read(saved_input(src_rel)).unwrap();
    let mut reader = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    let mut mutate = Some(mutate);
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        let opts = SimpleFileOptions::default();
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).unwrap();
            if name == "Metadata/project_settings.config"
                && let Some(edit) = mutate.take()
            {
                let mut json: serde_json::Value = serde_json::from_slice(&buf).unwrap();
                edit(json.as_object_mut().unwrap());
                buf = serde_json::to_vec(&json).unwrap();
            }
            writer.start_file(name, opts).unwrap();
            writer.write_all(&buf).unwrap();
        }
        writer.finish().unwrap();
    }
    let path = root.join(filename);
    fs::write(&path, out).unwrap();
    path
}

fn walk_files(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk_files(&path, base, out);
        } else {
            out.insert(
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
}

fn replace_cwd(bytes: &[u8], cwd: &Path) -> Vec<u8> {
    let cwd_bytes = cwd.to_string_lossy().into_owned().into_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if !cwd_bytes.is_empty() && bytes[i..].starts_with(&cwd_bytes) {
            out.extend_from_slice(b"<CWD>");
            i += cwd_bytes.len();
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

pub(super) fn compare_parity(
    runner: &OrcaRunner,
    name: &str,
    (action, options): (&[&str], &[&str]),
    inputs: &[PathBuf],
    expected_code: i32,
) {
    compare_parity_inner(
        runner,
        name,
        (action, options),
        inputs,
        (Some(expected_code), false),
    );
}

pub(super) fn compare_parity_dynamic(
    runner: &OrcaRunner,
    name: &str,
    (action, options): (&[&str], &[&str]),
    inputs: &[PathBuf],
) {
    compare_parity_inner(runner, name, (action, options), inputs, (None, false));
}

pub(super) fn compare_orient_parity(
    runner: &OrcaRunner,
    name: &str,
    (action, options): (&[&str], &[&str]),
    inputs: &[PathBuf],
    expected_code: i32,
) {
    compare_parity_inner(
        runner,
        name,
        (action, options),
        inputs,
        (Some(expected_code), true),
    );
}

fn info_stdout_suffix(bytes: &[u8]) -> &[u8] {
    let text = std::str::from_utf8(bytes).unwrap();
    let Some(offset) = text
        .find("\n[")
        .map(|i| i + 1)
        .or_else(|| text.starts_with('[').then_some(0))
    else {
        return bytes;
    };
    &bytes[offset..]
}

fn compare_parity_inner(
    runner: &OrcaRunner,
    name: &str,
    (action, options): (&[&str], &[&str]),
    inputs: &[PathBuf],
    (expected_code, strip_orient_stdout): (Option<i32>, bool),
) {
    let root = case_root(name);
    let mut argv: Vec<OsString> = vec!["--debug".into(), "0".into()];
    argv.extend(action.iter().map(OsString::from));
    argv.extend(options.iter().map(OsString::from));
    argv.extend(inputs.iter().map(|path| path.as_os_str().to_owned()));

    let run = |bin: &Path, side: &str| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(root.join(side))
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(&argv),
        )
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");

    let n_cwd = root.join("native");
    let a_cwd = root.join("ares");
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();

    if let Some(expected_code) = expected_code {
        assert_eq!(
            native.status.code(),
            Some(expected_code),
            "{name} Native exit ({root:?}): stderr={}",
            String::from_utf8_lossy(&native.stderr)
        );
    }
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{name} Ares exit ({root:?}): stderr={}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let a_stdout = replace_cwd(&ares.stdout, &a_cwd);
    let n_stdout = replace_cwd(&native.stdout, &n_cwd);
    if strip_orient_stdout {
        if action.contains(&"--info") {
            assert_eq!(
                info_stdout_suffix(&a_stdout),
                info_stdout_suffix(&n_stdout),
                "{name} info stdout differs ({root:?})"
            );
        }
    } else {
        assert_eq!(a_stdout, n_stdout, "{name} stdout differs ({root:?})");
    }
    assert_eq!(
        replace_cwd(&ares.stderr, &a_cwd),
        replace_cwd(&native.stderr, &n_cwd),
        "{name} stderr differs ({root:?})"
    );

    let mut n_files = BTreeSet::new();
    let mut a_files = BTreeSet::new();
    walk_files(&n_cwd, &n_cwd, &mut n_files);
    walk_files(&a_cwd, &a_cwd, &mut a_files);
    assert_eq!(a_files, n_files, "{name} files differ ({root:?})");

    for rel in &n_files {
        let n_bytes = fs::read(n_cwd.join(rel)).unwrap();
        let a_bytes = fs::read(a_cwd.join(rel)).unwrap();
        if rel.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&a_bytes),
                result_comparison_bytes(&n_bytes),
                "{name} {rel} differs ({root:?})"
            );
        } else if rel.ends_with(".gcode") {
            assert_eq!(
                normalize_gcode(&a_bytes),
                normalize_gcode(&n_bytes),
                "{name} {rel} differs ({root:?})"
            );
        } else if rel.ends_with(".3mf") {
            let a_members = archive_members(&a_bytes);
            let n_members = archive_members(&n_bytes);
            assert_eq!(
                a_members.iter().map(|(name, _)| name).collect::<Vec<_>>(),
                n_members.iter().map(|(name, _)| name).collect::<Vec<_>>(),
                "{name} {rel} members differ ({root:?})"
            );
            for ((member, a_data), (_, n_data)) in a_members.iter().zip(&n_members) {
                assert!(
                    a_data == n_data
                        || crate::case_support::export_3mf_model_settings::object_record_permutation(
                            member, a_data, n_data
                        ),
                    "{name} {rel} member {member} differs ({root:?})"
                );
            }
        } else {
            assert_eq!(a_bytes, n_bytes, "{name} {rel} differs ({root:?})");
        }
    }
}
