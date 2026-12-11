use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::export_3mf::{archive_members, compare_archive_members};
use super::super::export_3mf_sliced_rejection::multiobject_project;
use super::{comparator, invoke, write_saved_input};
use crate::OrcaRunner;

const BRIM_MEMBER: &str = "Metadata/brim_ear_points.txt";
const EAR_POINTS: &[u8] = b"object_id=1|-5.0 -5.0 -7.5 5.0\n";
const EAR_STORED: &[u8] =
    b"brim_points_format_version=0\nobject_id=1|-5.000000 -5.000000 -7.500000 5.000000\n";
const SECOND_EAR_STORED: &[u8] =
    b"brim_points_format_version=0\nobject_id=2|-5.000000 -5.000000 -7.500000 5.000000\n";
const UNSLICED: [&str; 5] = ["--arrange", "0", "--export-3mf", "export.3mf", "saved.3mf"];
const SLICED: [&str; 5] = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];

#[test]
fn saved_brim_ear_points_unsliced_export_matches_native() {
    check(Some(EAR_STORED), &UNSLICED, false);
}

#[test]
fn saved_brim_ear_points_sliced_export_matches_native() {
    check(Some(EAR_STORED), &SLICED, false);
}

#[test]
fn saved_second_object_brim_ear_points_sliced_export_matches_native() {
    check(Some(SECOND_EAR_STORED), &SLICED, true);
}

#[test]
fn saved_without_brim_ear_points_unsliced_export_matches_native() {
    check(None, &UNSLICED, false);
}

#[test]
fn saved_without_brim_ear_points_sliced_export_matches_native() {
    check(None, &SLICED, false);
}

fn check(stored: Option<&[u8]>, argv: &[&str; 5], second_object: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let saved = fs::read(source.join("saved.3mf")).unwrap();
    let saved = if second_object {
        multiobject_project(&saved, false)
    } else {
        saved
    };
    let project = match stored {
        Some(_) => {
            let member = if second_object {
                b"object_id=2|-5.0 -5.0 -7.5 5.0\n".as_slice()
            } else {
                EAR_POINTS
            };
            with_member(&saved, member)
        }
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
    match stored {
        Some(stored) => {
            let member = native_bytes
                .iter()
                .find(|(name, _)| name == BRIM_MEMBER)
                .unwrap_or_else(|| panic!("{BRIM_MEMBER} missing in {native_cwd:?}"));
            assert_eq!(member.1.as_slice(), stored, "{BRIM_MEMBER}");
        }
        None => assert!(
            native_bytes.iter().all(|(name, _)| name != BRIM_MEMBER),
            "{BRIM_MEMBER} present in {native_cwd:?}"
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

fn with_member(input: &[u8], member: &[u8]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    archive
        .start_file(BRIM_MEMBER, SimpleFileOptions::default())
        .unwrap();
    archive.write_all(member).unwrap();
    archive.finish().unwrap().into_inner()
}
