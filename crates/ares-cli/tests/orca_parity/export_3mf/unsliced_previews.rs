use std::fs;
use std::io::Write as _;
use std::path::Path;

use zip::{ZipWriter, write::SimpleFileOptions};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

const PREVIEWS: [&str; 5] = [
    "Metadata/plate_1.png",
    "Metadata/plate_1_small.png",
    "Metadata/plate_no_light_1.png",
    "Metadata/top_1.png",
    "Metadata/pick_1.png",
];
const FIELDS: [&str; 4] = [
    "thumbnail_file",
    "thumbnail_no_light_file",
    "top_file",
    "pick_file",
];

/// Re-export the tracked project once with live Native so the test input is
/// a complete Native-generated archive (full project settings, previews kept).
fn generated_input(bin: &Path, root: &Path) -> Vec<u8> {
    let cwd = root.join("generated");
    fs::create_dir_all(&cwd).unwrap();
    fs::write(
        cwd.join("input.3mf"),
        fs::read(
            repo_root().join("tests/parity/seam-position-random/x1c-seam-position-random.3mf"),
        )
        .unwrap(),
    )
    .unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args([
                "--arrange",
                "0",
                "--export-3mf",
                "generated.3mf",
                "input.3mf",
            ]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read(cwd.join("generated.3mf")).unwrap()
}

#[test]
fn unsliced_cli_export_preserves_loaded_plate_previews() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = root.join("input.3mf");
    fs::write(&input, generated_input(runner.bin(), root)).unwrap();

    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(&input, cwd.join("input.3mf")).unwrap();
        let argv = ["--arrange", "0", "--export-3mf", "saved.3mf", "input.3mf"];
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(argv),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("saved.3mf"))
    };

    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    // Full-archive harness normalization (export_3mf::compare_archive_members):
    // ordered member-name list equality, then per-member byte equality with the
    // sole exception of object_record_permutation for object records. This also
    // proves plate_1.json is dropped exactly as Native drops it.
    compare_archive_members(&native, &ares, &root.join("ares/saved.3mf"));

    let member = |members: &[(String, Vec<u8>)], name: &str| {
        members
            .iter()
            .find(|(entry, _)| entry == name)
            .unwrap_or_else(|| panic!("member {name} missing"))
            .1
            .clone()
    };
    for name in PREVIEWS {
        assert_eq!(member(&native, name), member(&ares, name), "{name} differs");
    }
    let settings = String::from_utf8(member(&ares, "Metadata/model_settings.config")).unwrap();
    for field in FIELDS {
        assert!(
            settings.contains(&format!("key=\"{field}\"")),
            "plate field {field} missing"
        );
    }
}

#[test]
fn unsliced_cli_export_without_previews_stays_unchanged() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = generated_input(runner.bin(), root);
    let mut zip = ZipWriter::new(fs::File::create(root.join("input.3mf")).unwrap());
    for (name, mut bytes) in archive_members_local(&source) {
        if PREVIEWS.contains(&name.as_str()) {
            continue;
        }
        if name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let text = text
                .lines()
                .filter(|line| !FIELDS.iter().any(|field| line.contains(field)))
                .collect::<Vec<_>>()
                .join("\n");
            bytes = text.into_bytes();
        }
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();

    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::copy(root.join("input.3mf"), cwd.join("input.3mf")).unwrap();
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--arrange", "0", "--export-3mf", "saved.3mf", "input.3mf"]),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("saved.3mf"))
    };

    let native = export(runner.bin(), "native-absent");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares-absent");
    // Same full-archive harness normalization as the preview witness.
    compare_archive_members(&native, &ares, &root.join("ares-absent/saved.3mf"));
    for members in [&native, &ares] {
        for name in PREVIEWS {
            assert!(
                members.iter().all(|(entry, _)| entry != name),
                "{name} must not appear without previews in the input"
            );
        }
        let settings =
            String::from_utf8(member_bytes(members, "Metadata/model_settings.config")).unwrap();
        for field in FIELDS {
            assert!(
                !settings.contains(&format!("key=\"{field}\"")),
                "plate field {field} must not appear without previews in the input"
            );
        }
    }
}

fn member_bytes(members: &[(String, Vec<u8>)], name: &str) -> Vec<u8> {
    members
        .iter()
        .find(|(entry, _)| entry == name)
        .unwrap_or_else(|| panic!("member {name} missing"))
        .1
        .clone()
}

fn archive_members_local(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut member = zip.by_index(index).unwrap();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut member, &mut data).unwrap();
            (member.name().to_owned(), data)
        })
        .collect()
}
