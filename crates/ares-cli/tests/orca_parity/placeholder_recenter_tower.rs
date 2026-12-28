use crate::OrcaRunner;
use serde_json::{Value, json};
use std::io::Cursor;
use std::path::Path;
use std::process::{Command, Output};
use zip::write::SimpleFileOptions;

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn project(source: &[u8]) -> Vec<u8> {
    rewrite(source, |config| {
        config["layer_change_gcode"] = json!(";WT={wipe_tower_x[0]} {wipe_tower_y[0]}");
        config["enable_prime_tower"] = json!("1");
    })
}

fn run(bin: &Path, dir: &Path, input: &[u8], args: &[&str]) -> Output {
    std::fs::create_dir_all(dir.join("out")).unwrap();
    std::fs::write(dir.join("input.3mf"), input).unwrap();
    Command::new(bin)
        .current_dir(dir)
        .args(args)
        .args(["--outputdir", "out", "input.3mf"])
        .output()
        .unwrap()
}

fn tower_line(out: &Output, dir: &Path) -> String {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{dir:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut files = Vec::new();
    collect(&dir.join("out"), &mut files);
    files.sort();
    let mut rows = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines().filter(|line| line.starts_with(";WT=")) {
            rows.push(line.to_owned());
        }
    }
    assert!(!rows.is_empty(), "{dir:?}: missing wipe tower row");
    rows.join("\n")
}

fn collect(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "gcode") {
            files.push(path);
        }
    }
}

fn compare(source: &[u8], label: &str, args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = project(source);
    let root = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    std::fs::create_dir_all(&native_dir).unwrap();
    std::fs::create_dir_all(&ares_dir).unwrap();
    let native = run(runner.bin(), &native_dir, &input, args);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &input,
        args,
    );
    assert_eq!(
        native.status.code(),
        ares.status.code(),
        "exit code {label}"
    );
    assert_eq!(
        tower_line(&native, &native_dir),
        tower_line(&ares, &ares_dir),
        "{label}"
    );
}

#[test]
fn wipe_tower_placeholders_follow_a_smaller_bed() {
    compare(
        TWO_PLATES,
        "slice4-smaller-",
        &[
            "--slice",
            "1",
            "--printable-area",
            "0x0,180x0,180x180,0x180",
        ],
    );
}

#[test]
fn wipe_tower_placeholders_follow_a_larger_bed() {
    compare(
        TWO_PLATES,
        "slice4-larger-",
        &[
            "--slice",
            "1",
            "--printable-area",
            "0x0,350x0,350x350,0x350",
        ],
    );
}

#[test]
fn wipe_tower_placeholders_follow_second_plate() {
    compare(TWO_PLATES, "slice4-plate2-", &["--slice", "2"]);
}

#[test]
fn wipe_tower_placeholders_follow_arrange() {
    compare(
        TWO_PLATES,
        "slice4-arrange-",
        &["--arrange", "1", "--slice", "1"],
    );
}

fn rewrite(source: &[u8], mut update: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut config: Value = serde_json::from_reader(entry).unwrap();
        update(&mut config);
        output
            .start_file(
                "Metadata/project_settings.config",
                SimpleFileOptions::DEFAULT,
            )
            .unwrap();
        serde_json::to_writer(&mut output, &config).unwrap();
    }
    output.finish().unwrap().into_inner()
}
