use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

const SOURCE: &str = "tests/parity/seam-position-random/x1c-seam-position-random.3mf";
const ALL_PREVIEWS: [&str; 5] = [
    "Metadata/plate_1.png",
    "Metadata/plate_1_small.png",
    "Metadata/plate_no_light_1.png",
    "Metadata/top_1.png",
    "Metadata/pick_1.png",
];
const ORIENT_PREVIEWS: [&str; 3] = [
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
const AUXILIARY_COVER: &str = "Auxiliaries/.thumbnails/thumbnail_3mf.png";
const AUXILIARY_PICTURE: &str = "Auxiliaries/Model Pictures/picture.webp";
const WEBP: &[u8] =
    b"RIFF\x1e\0\0\0WEBPVP8L\x11\0\0\0/\0\0\0\0\x07\xd0\xbbf\xf4\xbc\xff\x81\x88\xe8\x7f\0\0";

#[test]
fn unsliced_saved_orient_matches_native_with_saved_previews() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("preview-orient");
    let input = resaved_native(&runner, &root, "orient");
    let native = compare(&runner, &root, &input, &["--orient", "1"]);
    assert!(ALL_PREVIEWS[..2].iter().all(|name| !has(&native, name)));
    assert!(ORIENT_PREVIEWS.iter().all(|name| has(&native, name)));
    let settings = text(&native, "Metadata/model_settings.config");
    assert!(!settings.contains("key=\"thumbnail_file\""));
    assert!(
        FIELDS[1..]
            .iter()
            .all(|field| settings.contains(&format!("key=\"{field}\"")))
    );
}

#[test]
fn unsliced_saved_arrange_matches_native_with_saved_previews() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("preview-arrange");
    let input = resaved_native(&runner, &root, "arrange");
    let native = compare(&runner, &root, &input, &["--arrange", "1"]);
    assert!(ALL_PREVIEWS.iter().all(|name| !has(&native, name)));
    let settings = text(&native, "Metadata/model_settings.config");
    assert!(
        FIELDS
            .iter()
            .all(|field| !settings.contains(&format!("key=\"{field}\"")))
    );
}

#[test]
fn unsliced_saved_plain_matches_native_with_auxiliary_members() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("aux-plain");
    let (input, png) = aux_resaved(&runner, &root);
    let native = compare(&runner, &root, &input, &["--arrange", "0"]);
    assert!(ALL_PREVIEWS.iter().all(|name| has(&native, name)));
    assert_eq!(bytes(&native, AUXILIARY_COVER), png.as_slice());
    assert_eq!(bytes(&native, AUXILIARY_PICTURE), WEBP);
    let rels = text(&native, "_rels/.rels");
    assert!(rels.contains(
        "<Relationship Target=\"/Auxiliaries/.thumbnails/thumbnail_3mf.png\" Id=\"rel-2\" \
         Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail\"/>"
    ));
    assert!(rels.contains("cover-thumbnail-middle"));
    assert!(rels.contains("cover-thumbnail-small"));
}

#[test]
fn unsliced_saved_orient_matches_native_with_auxiliary_members() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("aux-orient");
    let (input, png) = aux_resaved(&runner, &root);
    let native = compare(&runner, &root, &input, &["--orient", "1"]);
    assert!(ALL_PREVIEWS[..2].iter().all(|name| !has(&native, name)));
    assert!(ORIENT_PREVIEWS.iter().all(|name| has(&native, name)));
    assert_eq!(bytes(&native, AUXILIARY_COVER), png.as_slice());
    assert_eq!(bytes(&native, AUXILIARY_PICTURE), WEBP);
    let rels = text(&native, "_rels/.rels");
    assert!(rels.contains("/Auxiliaries/.thumbnails/thumbnail_3mf.png"));
    assert!(!rels.contains("Metadata/plate_1.png"));
    let settings = text(&native, "Metadata/model_settings.config");
    assert!(!settings.contains("key=\"thumbnail_file\""));
    assert!(
        FIELDS[1..]
            .iter()
            .all(|field| settings.contains(&format!("key=\"{field}\"")))
    );
}

#[test]
fn unsliced_saved_arrange_matches_native_with_auxiliary_members() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("aux-arrange");
    let (input, png) = aux_resaved(&runner, &root);
    let native = compare(&runner, &root, &input, &["--arrange", "1"]);
    assert!(ALL_PREVIEWS.iter().all(|name| !has(&native, name)));
    assert_eq!(bytes(&native, AUXILIARY_COVER), png.as_slice());
    assert_eq!(bytes(&native, AUXILIARY_PICTURE), WEBP);
    let rels = text(&native, "_rels/.rels");
    assert!(rels.contains("/Auxiliaries/.thumbnails/thumbnail_3mf.png"));
    assert!(!rels.contains("Metadata/plate_1.png"));
}

fn resaved_native(runner: &OrcaRunner, root: &Path, tag: &str) -> Vec<u8> {
    let cwd = root.join(format!("{tag}-resave"));
    fs::create_dir_all(&cwd).unwrap();
    fs::copy(repo_root().join(SOURCE), cwd.join("input.3mf")).unwrap();
    run_native(
        runner,
        &cwd,
        &["--arrange", "0", "--export-3mf", "resaved.3mf", "input.3mf"],
    );
    fs::read(cwd.join("resaved.3mf")).unwrap()
}

fn aux_resaved(runner: &OrcaRunner, root: &Path) -> (Vec<u8>, Vec<u8>) {
    let resaved = resaved_native(runner, root, "aux");
    let png = bytes_from(&archive_bytes(&resaved), "Metadata/plate_1.png").to_vec();
    let cwd = root.join("aux-seed");
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("input.3mf"), with_auxiliary(&resaved, &png)).unwrap();
    run_native(
        runner,
        &cwd,
        &["--arrange", "0", "--export-3mf", "resaved.3mf", "input.3mf"],
    );
    let output = fs::read(cwd.join("resaved.3mf")).unwrap();
    let members = archive_bytes(&output);
    assert_eq!(bytes_from(&members, AUXILIARY_COVER), png.as_slice());
    assert_eq!(bytes_from(&members, AUXILIARY_PICTURE), WEBP);
    (output, png)
}

fn with_auxiliary(input: &[u8], png: &[u8]) -> Vec<u8> {
    let members = archive_bytes(input);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, payload) in members {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&payload).unwrap();
    }
    for (name, payload) in [(AUXILIARY_COVER, png), (AUXILIARY_PICTURE, WEBP)] {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(payload).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn compare(
    runner: &OrcaRunner,
    root: &Path,
    input: &[u8],
    args: &[&str],
) -> Vec<(String, Vec<u8>)> {
    let run = |bin: &Path, label: &str| {
        let cwd = root.join(label);
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        let mut argv = args.to_vec();
        argv.extend(["--export-3mf", "export.3mf", "input.3mf"]);
        let result = crate::runner::native_command::output(
            std::process::Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(&argv),
        );
        assert!(
            result.status.success(),
            "{bin:?} failed in {cwd:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&cwd.join("export.3mf"))
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare_archive_members(&native, &ares, &root.join("ares/export.3mf"));
    native
}

fn run_native(runner: &OrcaRunner, cwd: &Path, args: &[&str]) {
    let result = crate::runner::native_command::output(
        std::process::Command::new(runner.bin())
            .current_dir(cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args),
    );
    assert!(
        result.status.success(),
        "Native failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn archive_bytes(input: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut member = archive.by_index(index).unwrap();
            let mut payload = Vec::new();
            member.read_to_end(&mut payload).unwrap();
            (member.name().to_owned(), payload)
        })
        .collect()
}

fn has(members: &[(String, Vec<u8>)], name: &str) -> bool {
    members.iter().any(|(entry, _)| entry == name)
}

fn bytes<'a>(members: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    bytes_from(members, name)
}

fn bytes_from<'a>(members: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    &members
        .iter()
        .find(|(entry, _)| entry == name)
        .unwrap_or_else(|| panic!("missing member {name}"))
        .1
}

fn text(members: &[(String, Vec<u8>)], name: &str) -> String {
    String::from_utf8(bytes(members, name).to_vec()).unwrap()
}
