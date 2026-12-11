use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::export_3mf::{archive_members, compare_archive_members};
use super::{comparator, invoke, write_saved_input};
use crate::OrcaRunner;

const PROFILE_MEMBER: &str = "Metadata/layer_heights_profile.txt";
const STEP_PROFILE: &[u8] = b"object_id=1|0;0.3;0.3;0.15;0.6;0.15\n";
const STEP_STORED: &[u8] = b"object_id=1|0.000000;0.300000;0.300000;0.150000;0.600000;0.150000\n";
const RAMP_PROFILE: &[u8] = b"object_id=1|0;0.3;0.3;0.2;0.6;0.1\n";
const RAMP_STORED: &[u8] = b"object_id=1|0.000000;0.300000;0.300000;0.200000;0.600000;0.100000\n";
const UNSLICED: [&str; 5] = ["--arrange", "0", "--export-3mf", "export.3mf", "saved.3mf"];
const SLICED: [&str; 5] = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];

#[test]
fn saved_layer_height_profile_unsliced_export_matches_native() {
    check(Some((STEP_PROFILE, STEP_STORED)), &UNSLICED);
}

#[test]
fn saved_layer_height_profile_sliced_export_matches_native() {
    check(Some((STEP_PROFILE, STEP_STORED)), &SLICED);
}

#[test]
fn saved_layer_height_ramp_profile_sliced_export_matches_native() {
    check(Some((RAMP_PROFILE, RAMP_STORED)), &SLICED);
}

#[test]
fn saved_without_layer_height_profile_unsliced_export_matches_native() {
    check(None, &UNSLICED);
}

#[test]
fn saved_without_layer_height_profile_sliced_export_matches_native() {
    check(None, &SLICED);
}

fn check(profile: Option<(&[u8], &[u8])>, argv: &[&str; 5]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let saved = fs::read(source.join("saved.3mf")).unwrap();
    let project = match profile {
        Some((member, _)) => with_profile(&saved, member),
        None => saved,
    };

    let export = |bin: &Path, cwd: &Path| {
        fs::create_dir_all(cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), &project).unwrap();
        let code = invoke(bin, cwd, argv);
        assert_eq!(code, Some(0), "export in {cwd:?}");
        cwd.join("export.3mf")
    };

    let native_cwd = root.join("native/cwd");
    let native_path = export(runner.bin(), &native_cwd);
    let native_bytes = archive_members(&native_path);
    match profile {
        Some((_, stored)) => {
            let member = native_bytes
                .iter()
                .find(|(name, _)| name == PROFILE_MEMBER)
                .unwrap_or_else(|| panic!("{PROFILE_MEMBER} missing in {native_cwd:?}"));
            assert_eq!(member.1.as_slice(), stored, "{PROFILE_MEMBER}");
        }
        None => assert!(
            native_bytes.iter().all(|(name, _)| name != PROFILE_MEMBER),
            "{PROFILE_MEMBER} present in {native_cwd:?}"
        ),
    }

    let ares_cwd = root.join("ares/cwd");
    let ares_path = export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd);
    if argv == &UNSLICED {
        compare_archive_members(&native_bytes, &archive_members(&ares_path), &native_cwd);
    } else {
        comparator::compare_members(
            comparator::read_members(&native_path),
            comparator::read_members(&ares_path),
        );
    }
}

fn with_profile(input: &[u8], profile: &[u8]) -> Vec<u8> {
    // Rebuild member by member: appending to the native archive rewrites its
    // central headers inconsistently with the unchanged local headers.
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive
        .start_file(PROFILE_MEMBER, SimpleFileOptions::default())
        .unwrap();
    archive.write_all(profile).unwrap();
    archive.finish().unwrap().into_inner()
}
