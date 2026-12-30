//! `OrcaSlicer.cpp:6973-6980`: grow short maps and reset only logical slots.

use crate::runner::native_command::Command;
use std::{fs, path::Path};

use crate::{artifacts, runner::OrcaRunner, runner::native_stream_case::check};

const TOO_LONG: &[u8] =
    include_bytes!("../../../../../tests/parity/filament-map-length/x1c-cube-too-long.3mf");

#[test]
fn filament_map_longer_than_consumables_matches_complete_output() {
    check(
        ("filament-map-length", &["OrcaSlicer.cpp:6973-6980"]),
        "x1c-cube-too-long",
        TOO_LONG,
        "3de8de84dee7bbbdb45530a0c247e79896f43ed253f69bb6a5020cc46375ca13",
        (false, |_, _| {}),
    );
}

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

fn config_lines(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line == "; CONFIG_BLOCK_START" {
            inside = true;
        }
        if inside {
            lines.push(line.to_owned());
        }
        if line == "; CONFIG_BLOCK_END" {
            inside = false;
        }
        if line.starts_with("; filament_map") || line.starts_with("; flush_volumes_") {
            lines.push(line.to_owned());
        }
    }
    lines
}

#[test]
fn filament_map_longer_than_consumables_preserves_slicedata_and_config_header() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("filament-map-length-slicedata-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut sides = Vec::new();
    let ares_binary = Path::new(env!("CARGO_BIN_EXE_ares"));
    for (side, binary) in [("native", runner.bin().as_path()), ("ares", ares_binary)] {
        let cwd = root.join(side);
        fs::create_dir_all(cwd.join("out/cache")).unwrap();
        fs::write(cwd.join("saved.3mf"), TOO_LONG).unwrap();
        let output = Command::new(binary)
            .current_dir(&cwd)
            .args([
                "--debug",
                "0",
                "--export-slicedata",
                "out/cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{side} export failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let cache = cache_files(&root.join(side).join("out/cache"));
        let gcode = fs::read(cwd.join("out/plate_1.gcode")).unwrap();
        sides.push((cache, config_lines(&gcode)));
    }
    let (native_cache, native_config) = &sides[0];
    let (ares_cache, ares_config) = &sides[1];
    assert_eq!(ares_cache, native_cache, "exported slicedata cache differs");
    assert_eq!(ares_config, native_config, "G-code config header differs");
}
