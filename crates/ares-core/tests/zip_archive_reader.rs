//! `ZipArchiveReader`: ordinary ZIP archives (`FileArchiveDialog.cpp:225-270`), including folder
//! entries, special characters, duplicate names, raw and Unicode-path names, and per-entry errors.

use ares_core::ZipArchiveReader;

fn raw_zip(entries: &[RawEntry<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let offset = out.len() as u32;
        let crc = entry.crc.unwrap_or_else(|| crc32fast::hash(entry.data));
        let method = entry.method.unwrap_or(0);
        let flags = entry.flags;
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entry.extra.len() as u16).to_le_bytes());
        out.extend_from_slice(entry.name);
        out.extend_from_slice(entry.extra);
        out.extend_from_slice(entry.data);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&flags.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&(entry.extra.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(entry.name);
        central.extend_from_slice(entry.extra);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

struct RawEntry<'a> {
    name: &'a [u8],
    data: &'a [u8],
    flags: u16,
    method: Option<u16>,
    extra: &'a [u8],
    crc: Option<u32>,
}

#[test]
fn opens_folder_entries_special_characters_and_duplicate_names() {
    let bytes = raw_zip(&[
        RawEntry {
            name: b"folder/",
            data: b"",
            flags: 0,
            method: None,
            extra: &[],
            crc: None,
        },
        RawEntry {
            name: b"folder/50% #2.stl",
            data: b"percent",
            flags: 0,
            method: None,
            extra: &[],
            crc: None,
        },
        RawEntry {
            name: b"dup.stl",
            data: b"one",
            flags: 0,
            method: None,
            extra: &[],
            crc: None,
        },
        RawEntry {
            name: b"dup.stl",
            data: b"two",
            flags: 0,
            method: None,
            extra: &[],
            crc: None,
        },
    ]);
    let mut reader = ZipArchiveReader::open(bytes).unwrap();
    let names: Vec<_> = reader
        .entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["folder/", "folder/50% #2.stl", "dup.stl", "dup.stl"]
    );
    assert_eq!(reader.read(1).unwrap(), b"percent");
    assert_eq!(reader.read(2).unwrap(), b"one");
    assert_eq!(reader.read(3).unwrap(), b"two");
}

#[test]
fn decodes_raw_and_unicode_path_names() {
    let raw = b"caf\x82.stl";
    let mut extra = Vec::new();
    extra.extend_from_slice(&0x7075u16.to_le_bytes());
    let unicode = "café.stl".as_bytes();
    extra.extend_from_slice(&((5 + unicode.len()) as u16).to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&crc32fast::hash(raw).to_le_bytes());
    extra.extend_from_slice(unicode);
    let bytes = raw_zip(&[
        RawEntry {
            name: raw,
            data: b"a",
            flags: 0,
            method: None,
            extra: &extra,
            crc: None,
        },
        RawEntry {
            name: b"bad\xff.stl",
            data: b"b",
            flags: 0,
            method: None,
            extra: &[],
            crc: None,
        },
        RawEntry {
            name: "中文.stl".as_bytes(),
            data: b"c",
            flags: 0x0800,
            method: None,
            extra: &[],
            crc: None,
        },
    ]);
    let reader = ZipArchiveReader::open(bytes).unwrap();
    let names: Vec<_> = reader
        .entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["café.stl", "bad\u{FFFD}.stl", "中文.stl"]);
}

#[test]
fn unreadable_entries_fail_alone() {
    let good = b"good";
    let bad_crc = b"corrupt";
    let bytes = raw_zip(&[
        RawEntry {
            name: b"good.stl",
            data: good,
            flags: 0,
            method: None,
            extra: &[],
            crc: None,
        },
        RawEntry {
            name: b"bad-crc.stl",
            data: bad_crc,
            flags: 0,
            method: None,
            extra: &[],
            crc: Some(0),
        },
        RawEntry {
            name: b"encrypted.stl",
            data: b"secret",
            flags: 1,
            method: None,
            extra: &[],
            crc: None,
        },
        RawEntry {
            name: b"unknown-method.stl",
            data: b"x",
            flags: 0,
            method: Some(99),
            extra: &[],
            crc: None,
        },
    ]);
    let mut reader = ZipArchiveReader::open(bytes).unwrap();
    assert_eq!(reader.read(0).unwrap(), good);
    for index in 1..4 {
        assert!(reader.read(index).is_err(), "entry {index} must fail alone");
    }
    assert_eq!(reader.read(0).unwrap(), good);
}

/// `mz_zip_reader_read_central_dir` refuses the whole archive (`miniz.c:3785-3787`).
#[test]
fn masked_headers_refuse_the_archive() {
    let bytes = raw_zip(&[RawEntry {
        name: b"masked.stl",
        data: b"x",
        flags: 0x2000,
        method: None,
        extra: &[],
        crc: None,
    }]);
    assert!(ZipArchiveReader::open(bytes).is_err());
}
