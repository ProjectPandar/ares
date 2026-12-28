use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;

use md5::{Digest, Md5};
use regex::bytes::Regex;
use zip::{CompressionMethod, ZipArchive};

use super::super::export_3mf::parallel_members::{
    aligned_parallel_span, is_auxiliary, is_object_model, parallel_span,
};
use super::super::export_3mf_model_settings::object_record_permutation;

pub(crate) struct Member {
    pub(super) name: String,
    compression: CompressionMethod,
    central_header: [u8; 8],
    local_header: [u8; 6],
    attributes: [u8; 8],
    extra: Vec<u8>,
    comment: String,
    pub(super) bytes: Vec<u8>,
}

pub(crate) fn read_members(path: &Path) -> Vec<Member> {
    let archive = fs::read(path).unwrap();
    let eocd = archive
        .windows(4)
        .rposition(|window| window == b"PK\x05\x06")
        .expect("ZIP end of central directory");
    let count = usize::from(u16::from_le_bytes(
        archive[eocd + 10..eocd + 12].try_into().unwrap(),
    ));
    let mut central =
        u32::from_le_bytes(archive[eocd + 16..eocd + 20].try_into().unwrap()) as usize;
    let mut stream = Cursor::new(archive.as_slice());
    let mut members = Vec::with_capacity(count);
    for _ in 0..count {
        assert_eq!(&archive[central..central + 4], b"PK\x01\x02");
        let method =
            match u16::from_le_bytes(archive[central + 10..central + 12].try_into().unwrap()) {
                0 => CompressionMethod::STORE,
                8 => CompressionMethod::DEFLATE,
                method => panic!("unsupported ZIP compression method {method}"),
            };
        let name_len = usize::from(u16::from_le_bytes(
            archive[central + 28..central + 30].try_into().unwrap(),
        ));
        let extra_len = usize::from(u16::from_le_bytes(
            archive[central + 30..central + 32].try_into().unwrap(),
        ));
        let comment_len = usize::from(u16::from_le_bytes(
            archive[central + 32..central + 34].try_into().unwrap(),
        ));
        let local_offset =
            u32::from_le_bytes(archive[central + 42..central + 46].try_into().unwrap()) as usize;
        let name =
            String::from_utf8(archive[central + 46..central + 46 + name_len].to_vec()).unwrap();
        let extra_start = central + 46 + name_len;
        let comment_start = extra_start + extra_len;
        let comment =
            String::from_utf8(archive[comment_start..comment_start + comment_len].to_vec())
                .unwrap();
        let local = local_offset;
        assert_eq!(&archive[local..local + 4], b"PK\x03\x04");
        let local_name_len = usize::from(u16::from_le_bytes(
            archive[local + 26..local + 28].try_into().unwrap(),
        ));
        assert_eq!(
            &archive[local + 30..local + 30 + local_name_len],
            name.as_bytes()
        );
        let mut entry = zip::read::read_zipfile_from_stream(&mut stream)
            .unwrap()
            .expect("local ZIP member");
        assert_eq!(entry.name_raw(), name.as_bytes());
        assert_eq!(entry.compression(), method);
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        members.push(Member {
            name,
            compression: method,
            central_header: archive[central + 4..central + 12].try_into().unwrap(),
            local_header: archive[local + 4..local + 10].try_into().unwrap(),
            attributes: archive[central + 34..central + 42].try_into().unwrap(),
            extra: archive[extra_start..extra_start + extra_len].to_vec(),
            comment,
            bytes,
        });
        central += 46 + name_len + extra_len + comment_len;
    }
    assert!(
        zip::read::read_zipfile_from_stream(&mut stream)
            .unwrap()
            .is_none()
    );
    assert!(
        !archive[central..].starts_with(b"PK\x01\x02"),
        "ZIP member omitted at the end of the central directory"
    );
    members
}

fn is_plate_gcode(name: &str) -> bool {
    name.strip_prefix("Metadata/plate_")
        .and_then(|file| file.strip_suffix(".gcode"))
        .is_some_and(|plate| {
            !plate.is_empty()
                && !plate.starts_with('0')
                && plate.bytes().all(|byte| byte.is_ascii_digit())
        })
}

pub(super) fn sort_object_models(members: &mut [Member]) {
    let span = parallel_span(
        members.iter().map(|member| member.name.as_str()),
        is_object_model,
    );
    members[span].sort_unstable_by(|a, b| a.name.cmp(&b.name));
}

fn sort_parallel_pair(native: &mut [Member], ares: &mut [Member], belongs: fn(&str) -> bool) {
    let (native_span, ares_span) = aligned_parallel_span(
        native.iter().map(|member| member.name.as_str()),
        ares.iter().map(|member| member.name.as_str()),
        belongs,
    );
    native[native_span].sort_unstable_by(|a, b| a.name.cmp(&b.name));
    ares[ares_span].sort_unstable_by(|a, b| a.name.cmp(&b.name));
}

fn normalize_plate_gcodes(members: &mut [Member], banner: &Regex) {
    for index in 0..members.len() {
        if !is_plate_gcode(&members[index].name) {
            continue;
        }
        let checksum = format!("{}.md5", members[index].name);
        let checksum_index = members
            .iter()
            .position(|member| member.name == checksum)
            .unwrap();
        let gcode = &members[index].bytes;
        assert_eq!(
            members[checksum_index].bytes,
            format!("{:X}", Md5::digest(gcode)).as_bytes(),
            "{checksum}"
        );
        assert_eq!(
            banner.find_iter(gcode).count(),
            1,
            "{}",
            members[index].name
        );
        let normalized = banner
            .replace(
                gcode,
                b"; generated by <producer> on <timestamp>".as_slice(),
            )
            .into_owned();
        members[checksum_index].bytes = format!("{:X}", Md5::digest(&normalized)).into_bytes();
        members[index].bytes = normalized;
    }
}

/// ARD 0123: the wipe tower record's two uninitialised Native floats are
/// excluded from comparisons; every other field stays strict.
#[cfg(target_os = "linux")]
pub(crate) fn exclude_wipe_tower_bbox(members: &mut [Member]) {
    for member in members
        .iter_mut()
        .filter(|member| member.name == "Metadata/plate_1.json")
    {
        let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&member.bytes) else {
            continue;
        };
        let objects = value
            .get_mut("bbox_objects")
            .and_then(|v| v.as_array_mut())
            .into_iter()
            .flatten();
        for object in objects {
            if object.get("name").and_then(|v| v.as_str()) == Some("wipe_tower")
                && let Some(map) = object.as_object_mut()
            {
                map.remove("area");
                map.remove("layer_height");
            }
        }
        member.bytes = serde_json::to_vec(&value).unwrap();
    }
}

pub(crate) fn compare_members(mut native: Vec<Member>, mut ares: Vec<Member>) {
    let banner = Regex::new(
        r"(?m)^; generated by [^\r\n]+ on [0-9]{4}-[0-9]{2}-[0-9]{2} at [0-9]{2}:[0-9]{2}:[0-9]{2}$",
    )
    .unwrap();
    for belongs in [is_object_model, is_plate_gcode, is_auxiliary] {
        sort_parallel_pair(&mut native, &mut ares, belongs);
    }
    for members in [&mut native, &mut ares] {
        normalize_plate_gcodes(members, &banner);
    }
    assert_eq!(native.len(), ares.len());
    for (native, ares) in native.into_iter().zip(ares) {
        assert_eq!(native.name, ares.name);
        assert_eq!(native.compression, ares.compression, "{}", native.name);
        assert_eq!(
            native.central_header, ares.central_header,
            "{} central version, flags and method",
            native.name
        );
        assert_eq!(
            native.local_header, ares.local_header,
            "{} local version, flags and method",
            native.name
        );
        assert_eq!(
            native.attributes, ares.attributes,
            "{} attributes",
            native.name
        );
        assert_eq!(native.extra, ares.extra, "{} extra fields", native.name);
        assert_eq!(native.comment, ares.comment, "{} comment", native.name);

        if native.bytes == ares.bytes
            || object_record_permutation(&native.name, &native.bytes, &ares.bytes)
        {
            continue;
        }
        let mismatch = native
            .bytes
            .iter()
            .zip(&ares.bytes)
            .position(|(n, a)| n != a);
        panic!(
            "{} differs at byte {mismatch:?}: lengths Native {}, Ares {}",
            native.name,
            native.bytes.len(),
            ares.bytes.len(),
        );
    }
}
