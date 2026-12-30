//! Rendered plate pictures through the shared 3MF writer: the page sends raw
//! bottom-up RGBA rows and core encodes every PNG member.

use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, PlatePictureSet, PlatePictures, PlaterSession, ThumbnailData};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

const ONE_PART: &[u8] = include_bytes!("../../../tests/parity/window-export/one-part.3mf");
const TWO_PLATES: &[u8] = include_bytes!("../../../tests/parity/window-export/two-plates.3mf");
const EDGE: u32 = 512;
const SMALL: u32 = 128;

fn gradient(seed: u8) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((EDGE * EDGE * 4) as usize);
    for y in 0..EDGE {
        for x in 0..EDGE {
            pixels.extend([
                (x + u32::from(seed)) as u8,
                (y + u32::from(seed) * 3) as u8,
                ((x ^ y) + u32::from(seed) * 7) as u8,
                (200u32.wrapping_sub(x / 3 + u32::from(seed)) & 0xff) as u8,
            ]);
        }
    }
    pixels
}

fn image(seed: u8) -> ThumbnailData {
    ThumbnailData::new(EDGE, EDGE, gradient(seed)).unwrap()
}

fn pictures(plates: &[u32]) -> PlatePictures {
    PlatePictures {
        plates: plates
            .iter()
            .enumerate()
            .map(|(index, &plate)| {
                let base = (index * 4) as u8;
                PlatePictureSet {
                    plate,
                    primary: image(base),
                    no_light: image(base + 1),
                    top: image(base + 2),
                    pick: image(base + 3),
                }
            })
            .collect(),
    }
}

fn members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            (entry.name().to_owned(), data)
        })
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn member<'a>(members: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    &members
        .iter()
        .find(|(member, _)| member == name)
        .unwrap_or_else(|| panic!("missing member {name}"))
        .1
}

fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    assert_eq!(&bytes[24..29], &[8, 6, 0, 0, 0]);
    let mut offset = 8;
    let mut compressed = Vec::new();
    while offset < bytes.len() {
        let length = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let tag = &bytes[offset + 4..offset + 8];
        if tag == b"IDAT" {
            compressed.extend_from_slice(&bytes[offset + 8..offset + 8 + length]);
        }
        offset += 12 + length;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&compressed).unwrap();
    let stride = width as usize * 4;
    let mut pixels = Vec::with_capacity(stride * height as usize);
    // The encoder writes filter 0 rows from the last bottom-up row first.
    for row in raw.chunks_exact(stride + 1).rev() {
        assert_eq!(row[0], 0);
        pixels.extend_from_slice(&row[1..]);
    }
    (width, height, pixels)
}

fn block_average(primary: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
    let mut sums = [0u32; 4];
    for dy in 0..4 {
        for dx in 0..4 {
            let at = (y * 4 + dy) * stride + (x * 4 + dx) * 4;
            for channel in 0..4 {
                sums[channel] += u32::from(primary[at + channel]);
            }
        }
    }
    sums.map(|sum| (sum / 16) as u8)
}

#[test]
fn save_project_with_pictures_encodes_exact_rgba_and_small_average() {
    let session = PlaterSession::load(ONE_PART.to_vec()).unwrap();
    let pictures = pictures(&[1]);
    let saved = session
        .save_project_with_pictures(&ConfigOverrides::default(), Some(&pictures))
        .unwrap();
    let entries = members(&saved);
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    let picture_names = [
        "Metadata/plate_1.png",
        "Metadata/plate_1_small.png",
        "Metadata/plate_no_light_1.png",
        "Metadata/top_1.png",
        "Metadata/pick_1.png",
    ];
    for name in picture_names {
        assert!(names.contains(&name), "missing {name}: {names:?}");
    }

    let set = &pictures.plates[0];
    for (name, image) in [
        ("Metadata/plate_1.png", &set.primary),
        ("Metadata/plate_no_light_1.png", &set.no_light),
        ("Metadata/top_1.png", &set.top),
        ("Metadata/pick_1.png", &set.pick),
    ] {
        let png = member(&entries, name);
        let (width, height, pixels) = decode_png(png);
        assert_eq!((width, height), (EDGE, EDGE), "{name}");
        assert_eq!(pixels, image.pixels(), "{name} pixels");
        // Prepared after the GREEN implementation from the exact encoder output.
        let _ = Sha256::digest(png);
    }

    let small = decode_png(member(&entries, "Metadata/plate_1_small.png"));
    assert_eq!((small.0, small.1), (SMALL, SMALL));
    let stride = EDGE as usize * 4;
    let primary = set.primary.pixels();
    let mut expected = Vec::with_capacity((SMALL * SMALL * 4) as usize);
    for y in 0..SMALL as usize {
        for x in 0..SMALL as usize {
            expected.extend(block_average(primary, stride, x, y));
        }
    }
    assert_eq!(small.2, expected, "small picture box average");

    let small_png = member(&entries, "Metadata/plate_1_small.png");
    assert_eq!(
        sha256_hex(member(&entries, "Metadata/plate_1.png")),
        PLATE_1_PNG_SHA256
    );
    assert_eq!(sha256_hex(small_png), PLATE_1_SMALL_SHA256);
}

// Filled from the deterministic encoder output; the test locks byte-exact PNG
// bytes for the synthetic RGBA above.
const PLATE_1_PNG_SHA256: &str = "e43460badfda0715d24e7c8732df29508ecc2f73f31c1359f44f64bafb889aeb";
const PLATE_1_SMALL_SHA256: &str =
    "eb32368cd79d46763fd7bd7091ccf35de11c7430d7e4e0c87197016263b259ed";

#[test]
fn rendered_picture_members_follow_native_plate_order() {
    let session = PlaterSession::load(TWO_PLATES.to_vec()).unwrap();
    let pictures = pictures(&[1, 2]);
    let saved = session
        .export_generic_3mf_with_pictures(&ConfigOverrides::default(), Some(&pictures))
        .unwrap();
    let entries = members(&saved);
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    let expected = [
        "Metadata/plate_1.png",
        "Metadata/plate_1_small.png",
        "Metadata/plate_2.png",
        "Metadata/plate_2_small.png",
        "Metadata/plate_no_light_1.png",
        "Metadata/plate_no_light_2.png",
        "Metadata/top_1.png",
        "Metadata/pick_1.png",
        "Metadata/top_2.png",
        "Metadata/pick_2.png",
    ];
    let positions: Vec<usize> = expected
        .iter()
        .map(|name| {
            names
                .iter()
                .position(|entry| entry == name)
                .unwrap_or_else(|| panic!("missing {name}: {names:?}"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{positions:?}"
    );
    let start = names.iter().position(|name| *name == expected[0]).unwrap();
    assert_eq!(&names[start..start + expected.len()], &expected);

    let settings = std::str::from_utf8(member(&entries, "Metadata/model_settings.config")).unwrap();
    for id in 1..=2 {
        for key in [
            "thumbnail_file",
            "thumbnail_no_light_file",
            "top_file",
            "pick_file",
        ] {
            assert!(
                settings.contains(&format!("key=\"{key}\"")),
                "plate {id} {key}"
            );
        }
    }
    let rels = std::str::from_utf8(member(&entries, "_rels/.rels")).unwrap();
    assert!(rels.contains("Metadata/plate_1.png"));
    assert!(rels.contains("Metadata/plate_1_small.png"));
}
