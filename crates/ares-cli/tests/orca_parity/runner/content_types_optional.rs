#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::OrcaRunner;
use crate::{load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes};

const SOURCE: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const CONTENT_TYPES: &str = "[Content_Types].xml";
const SLICE_INFO: &str = "Metadata/slice_info.config";

#[test]
fn cli_slice_accepts_3mf_with_complete_content_types() {
    compare_slice("control", SOURCE);
}

#[test]
fn cli_slice_accepts_3mf_without_content_types() {
    compare_slice("missing-content-types", &variant(false, false));
}

#[test]
fn cli_slice_accepts_3mf_without_content_types_or_slice_info() {
    compare_slice("missing-content-types-configless", &variant(false, true));
}

#[test]
fn cli_slice_accepts_3mf_without_png_content_type_or_slice_info() {
    compare_slice("missing-png-content-type", &variant(true, true));
}

fn compare_slice(name: &str, project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("content-types-optional-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = run(runner.bin(), &root, name, "native", project);
    assert_eq!(native.status.code(), Some(0), "Native {name}: {root:?}");
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        name,
        "ares",
        project,
    );
    assert_eq!(ares.status.code(), Some(0), "Ares {name}: {root:?}");
    let native_dir = root.join(name).join("native").join("out");
    let ares_dir = root.join(name).join("ares").join("out");
    assert_eq!(
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        "result differs for {name}: {root:?}"
    );
    assert_eq!(
        banner_normalized(&fs::read(native_dir.join("plate_1.gcode")).unwrap()),
        banner_normalized(&fs::read(ares_dir.join("plate_1.gcode")).unwrap()),
        "G-code differs for {name}: {root:?}"
    );
}

fn run(bin: &Path, root: &Path, case: &str, engine: &str, project: &[u8]) -> Output {
    let cwd = root.join(case).join(engine);
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), project).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .args(["--slice", "1", "--outputdir", "out", "input.3mf"])
        .output()
        .unwrap();
    fs::write(cwd.join("stdout"), &output.stdout).unwrap();
    fs::write(cwd.join("stderr"), &output.stderr).unwrap();
    fs::write(cwd.join("argv"), b"--slice 1 --outputdir out input.3mf\n").unwrap();
    output
}

fn variant(missing_png: bool, omit_slice_info: bool) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(SOURCE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        if name == CONTENT_TYPES {
            if !missing_png {
                continue;
            }
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            let bytes = bytes
                .split(|byte| *byte == b'\n')
                .filter(|line| !line.windows(3).any(|part| part == b"png"))
                .flat_map(|line| line.iter().copied().chain(*b"\n"))
                .collect::<Vec<_>>();
            output
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(member.compression()),
                )
                .unwrap();
            output.write_all(&bytes).unwrap();
            continue;
        }
        if omit_slice_info && name == SLICE_INFO {
            continue;
        }
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        output
            .start_file(
                name,
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
