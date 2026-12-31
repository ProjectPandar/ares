use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Read as _, Write as _},
    path::Path,
};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::route_harness::parity_fixture;
use crate::case_support::export_3mf::{archive_members, compare_archive_members};
use crate::runner::OrcaRunner;

const ROTATED_Z: &str = "0.8660254037844386 0.5 0 -0.5 0.8660254037844386 0 0 0 1 110 110 5";
const REFLECTED_SCALED: &str = "0 -1.5 0 -1.25 0 0 0 0 0.75 110 110 5";

fn rewrite_member(input: &[u8], member: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewritten = false;
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == member {
            bytes = edit(&String::from_utf8(bytes).unwrap()).into_bytes();
            rewritten = true;
        }
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    assert!(rewritten, "missing archive member {member}");
    archive.finish().unwrap().into_inner()
}

fn replace_item_transforms(text: &str, transform: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if line.contains("<item ") && line.contains("transform=\"") {
            let start = line.find("transform=\"").unwrap() + "transform=\"".len();
            let end = start + line[start..].find('"').unwrap();
            out.push_str(&line[..start]);
            out.push_str(transform);
            out.push_str(&line[end..]);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn disable_auto_drop(text: &str) -> String {
    text.replace("auto_drop=\"1\"", "auto_drop=\"0\"")
}

fn add_module(text: &str) -> String {
    let name = text.find("<metadata key=\"name\"").unwrap();
    let end = name + text[name..].find("/>").unwrap() + 2;
    format!(
        "{}\n    <metadata key=\"module\" value=\"foo\"/>{}",
        &text[..end],
        &text[end..]
    )
}

fn native_saved_input(runner: &OrcaRunner, dir: &Path, seed: &str) -> Vec<u8> {
    fs::create_dir_all(dir).unwrap();
    let result = Command::new(runner.bin())
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--arrange", "0", "--export-3mf", "saved.3mf"])
        .arg(parity_fixture(seed))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Native input generation failed for {seed}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(dir.join("saved.3mf")).unwrap()
}

fn run_export(bin: impl AsRef<std::ffi::OsStr>, dir: &Path, extra: &[&str]) -> Vec<u8> {
    fs::create_dir_all(dir).unwrap();
    let mut command = Command::new(bin);
    command
        .current_dir(dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    command
        .args(extra)
        .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"]);
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(dir.join("export.3mf")).unwrap()
}

struct Case {
    label: &'static str,
    seed: &'static str,
    transform: Option<&'static str>,
    auto_drop_off: bool,
    module: bool,
    extra: &'static [&'static str],
}

#[test]
fn saved_project_transforms_and_metadata_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("saved-transform-export-")
        .tempdir()
        .unwrap();
    let cases = [
        Case {
            label: "rotated-scaled-mirrored",
            seed: "saved-painted/pshared.3mf",
            transform: Some(REFLECTED_SCALED),
            auto_drop_off: false,
            module: false,
            extra: &[],
        },
        Case {
            label: "part-extruder-precise-seam",
            seed: "saved-precise-seam-volumes/dormant.3mf",
            transform: Some(ROTATED_Z),
            auto_drop_off: false,
            module: false,
            extra: &[],
        },
        Case {
            label: "negative-volume",
            seed: "saved-nonordinary-volumes/negative.3mf",
            transform: Some(ROTATED_Z),
            auto_drop_off: false,
            module: false,
            extra: &[],
        },
        Case {
            label: "modifier-volume",
            seed: "saved-nonordinary-volumes/modifier.3mf",
            transform: Some(ROTATED_Z),
            auto_drop_off: false,
            module: false,
            extra: &[],
        },
        Case {
            label: "auto-drop-off",
            seed: "saved-painted/pshared.3mf",
            transform: Some(ROTATED_Z),
            auto_drop_off: true,
            module: false,
            extra: &[],
        },
        Case {
            label: "module-metadata",
            seed: "saved-painted/pshared.3mf",
            transform: Some(ROTATED_Z),
            auto_drop_off: false,
            module: true,
            extra: &[],
        },
        Case {
            label: "two-instances",
            seed: "saved-affine-instances/rotated-duplicate.3mf",
            transform: None,
            auto_drop_off: false,
            module: false,
            extra: &[],
        },
        Case {
            label: "ground-face-normal",
            seed: "saved-painted/pshared.3mf",
            transform: None,
            auto_drop_off: false,
            module: false,
            extra: &["--ground-face-normal", "1,0,0"],
        },
    ];
    for case in cases {
        let root = tmp.path().join(case.label);
        let mut input = native_saved_input(&runner, &root.join("source"), case.seed);
        if let Some(transform) = case.transform {
            input = rewrite_member(&input, "3D/3dmodel.model", |text| {
                replace_item_transforms(text, transform)
            });
        }
        if case.auto_drop_off {
            input = rewrite_member(&input, "Metadata/model_settings.config", disable_auto_drop);
        }
        if case.module {
            input = rewrite_member(&input, "Metadata/model_settings.config", add_module);
        }
        let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
        for dir in [&native_dir, &ares_dir] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("input.3mf"), &input).unwrap();
        }
        let native_bytes = run_export(runner.bin(), &native_dir, case.extra);
        let ares_bytes = run_export(env!("CARGO_BIN_EXE_ares"), &ares_dir, case.extra);
        let (native_3mf, ares_3mf) = (native_dir.join("export.3mf"), ares_dir.join("export.3mf"));
        assert_eq!(native_bytes, fs::read(&native_3mf).unwrap());
        assert_eq!(ares_bytes, fs::read(&ares_3mf).unwrap());
        compare_archive_members(
            &archive_members(&native_3mf),
            &archive_members(&ares_3mf),
            &ares_3mf,
        );
        let reimport = root.join("reimport");
        for (label, bytes) in [("from-native", &native_bytes), ("from-ares", &ares_bytes)] {
            let dir = reimport.join(label);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("input.3mf"), bytes).unwrap();
            let archive = run_export(runner.bin(), &dir, &[]);
            let path = dir.join("export.3mf");
            assert_eq!(archive, fs::read(&path).unwrap());
            if label == "from-native" {
                fs::write(reimport.join("expected.3mf"), archive).unwrap();
            }
        }
        compare_archive_members(
            &archive_members(&reimport.join("expected.3mf")),
            &archive_members(&reimport.join("from-ares/export.3mf")),
            &reimport.join("from-ares/export.3mf"),
        );
    }
}
