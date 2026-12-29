use std::{
    fs,
    io::{Cursor, Read as _, Write as _},
    path::{Path, PathBuf},
};

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::{
    case_support::export_3mf::{archive_members, compare_archive_members},
    runner::OrcaRunner,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn pair_dirs(name: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("archive-details-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join("in/p.3mf");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

fn rewrite_zip(
    input: &[u8],
    mut rewrite: impl FnMut(&str, Vec<u8>) -> (String, Vec<u8>),
) -> Vec<u8> {
    let mut zin = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zout = ZipWriter::new(&mut out);
        for index in 0..zin.len() {
            let mut entry = zin.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            let (name, data) = rewrite(&name, data);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zout.start_file(name, options).unwrap();
            zout.write_all(&data).unwrap();
        }
        zout.finish().unwrap();
    }
    out.into_inner()
}

fn compare_export_3mf(runner: &OrcaRunner, label: &str, fixture: &[u8], args: &[&str]) {
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, fixture);
    let native = run_native(runner, &n, args);
    let ares = run_ares(&a, None, args);
    assert_eq!(
        native.code,
        Some(0),
        "{label}: native stderr {}",
        native.stderr
    );
    assert_eq!(ares.code, Some(0), "{label}: ares stderr {}", ares.stderr);
    assert_eq!(ares.stderr, native.stderr, "{label}: stderr");
    let native_3mf = n.join("out/o.3mf");
    let ares_3mf = a.join("out/o.3mf");
    compare_archive_members(
        &archive_members(&native_3mf),
        &archive_members(&ares_3mf),
        &ares_3mf,
    );
}

#[test]
fn saved_backslash_preview_members_are_not_exported_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fs::read(parity_fixture(
        "saved-many-plates/images-on-first-plate.3mf",
    ))
    .unwrap();
    let mutated = rewrite_zip(&fixture, |name, data| {
        if name.starts_with("Metadata/") && name.ends_with(".png") {
            (name.replace('/', "\\"), data)
        } else {
            (name.to_owned(), data)
        }
    });
    let label = "backslash-previews";
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, &mutated);
    let args = ["--export-3mf", "o.3mf", "in/p.3mf"];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(
        native.code,
        Some(0),
        "{label}: native stderr {}",
        native.stderr
    );
    assert_eq!(ares.code, Some(0), "{label}: ares stderr {}", ares.stderr);
    let native_3mf = n.join("out/o.3mf");
    let ares_3mf = a.join("out/o.3mf");
    compare_archive_members(
        &archive_members(&native_3mf),
        &archive_members(&ares_3mf),
        &ares_3mf,
    );
    assert!(
        archive_members(&ares_3mf)
            .iter()
            .all(|(name, _)| !name.contains('\\'))
    );
}
