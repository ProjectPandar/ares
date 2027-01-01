use super::common::*;
use ares_core::texture_displacement::{
    DecodedHeightTexture, LayerImage, TextureDisplacementLayer, decode_colored_png,
    decode_height_texture, decode_png, is_decodable_8bit_png, is_png,
};

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut offset = 0usize;
    loop {
        let end = (offset + 65_535).min(raw.len());
        let chunk = &raw[offset..end];
        let last = end == raw.len();
        out.push(u8::from(last));
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
        offset = end;
        if last {
            break;
        }
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_input = kind.to_vec();
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    out
}

struct PngSpec {
    bit_depth: u8,
    color_type: u8,
    interlace: u8,
    extra: Vec<(&'static [u8; 4], Vec<u8>)>,
    truncate: usize,
    bad_crc: bool,
}

macro_rules! make_png {
    ($w:expr, $h:expr, $bd:expr, $ct:expr, $rows:expr, $inter:expr, $extra:expr, $trunc:expr, $bad:expr $(,)?) => {
        make_png_impl(
            $w,
            $h,
            $rows,
            &PngSpec {
                bit_depth: $bd,
                color_type: $ct,
                interlace: $inter,
                extra: $extra.to_vec(),
                truncate: $trunc,
                bad_crc: $bad,
            },
        )
    };
}

fn make_png_impl(width: u32, height: u32, rows: &[Vec<u8>], spec: &PngSpec) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[spec.bit_depth, spec.color_type, 0, 0, spec.interlace]);
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    for (kind, data) in &spec.extra {
        out.extend_from_slice(&png_chunk(kind, data));
    }
    let mut raw = Vec::new();
    for row in rows {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut idat = png_chunk(b"IDAT", &zlib_stored(&raw));
    if spec.bad_crc {
        let n = idat.len();
        idat[n - 1] ^= 0xff;
    }
    out.extend_from_slice(&idat);
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    if spec.truncate > 0 {
        out.truncate(out.len() - spec.truncate);
    }
    out
}

fn adam7_rows(width: usize, height: usize, pixels: &[Vec<Vec<u8>>]) -> Vec<Vec<u8>> {
    let passes = [
        (0usize, 0usize, 8usize, 8usize),
        (4, 0, 8, 8),
        (0, 4, 4, 8),
        (2, 0, 4, 4),
        (0, 2, 2, 4),
        (1, 0, 2, 2),
        (0, 1, 1, 2),
    ];
    let mut rows = Vec::new();
    for (x0, y0, dx, dy) in passes {
        let xs: Vec<usize> = (x0..width).step_by(dx).collect();
        let ys: Vec<usize> = (y0..height).step_by(dy).collect();
        if xs.is_empty() || ys.is_empty() {
            continue;
        }
        for y in ys {
            let mut row = Vec::new();
            for &x in &xs {
                row.extend_from_slice(&pixels[y][x]);
            }
            rows.push(row);
        }
    }
    rows
}

fn cases() -> Vec<(&'static str, Vec<u8>)> {
    let gray_rows: Vec<Vec<u8>> = vec![vec![1, 2, 3, 4], vec![5, 6, 7, 8]];
    let gray16_rows: Vec<Vec<u8>> =
        vec![vec![1, 0, 2, 0, 3, 0, 4, 0], vec![5, 0, 6, 0, 7, 0, 8, 0]];
    let gray_alpha: Vec<Vec<u8>> = vec![
        vec![1, 255, 2, 255, 3, 255, 4, 255],
        vec![5, 255, 6, 255, 7, 255, 8, 255],
    ];
    let rgb_row = vec![1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    let rgba_row = vec![1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    let rgb16_row: Vec<u8> = [1u16, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let gray_pixels: Vec<Vec<Vec<u8>>> = (0..8)
        .map(|y| {
            (0..8)
                .map(|x| vec![((x * 10 + y * 3) % 256) as u8])
                .collect()
        })
        .collect();
    let rgb_pixels: Vec<Vec<Vec<u8>>> = (0..8)
        .map(|y| {
            (0..8)
                .map(|x| {
                    let v = ((x * 10 + y * 3) % 256) as u8;
                    vec![v, v.wrapping_add(1), v.wrapping_add(2)]
                })
                .collect()
        })
        .collect();
    vec![
        ("gray8", make_png!(4, 2, 8, 0, &gray_rows, 0, &[], 0, false)),
        (
            "gray16",
            make_png!(4, 2, 16, 0, &gray16_rows, 0, &[], 0, false),
        ),
        (
            "gray-alpha",
            make_png!(4, 2, 8, 4, &gray_alpha, 0, &[], 0, false),
        ),
        (
            "palette",
            make_png!(
                4,
                2,
                8,
                3,
                &[vec![0, 1, 0, 1], vec![1, 0, 1, 0]],
                0,
                &[(b"PLTE", vec![10, 20, 30, 40, 50, 60])],
                0,
                false,
            ),
        ),
        (
            "rgb",
            make_png!(
                4,
                2,
                8,
                2,
                &[rgb_row.clone(), rgb_row.clone()],
                0,
                &[],
                0,
                false,
            ),
        ),
        (
            "rgba",
            make_png!(
                4,
                2,
                8,
                6,
                &[rgba_row.clone(), rgba_row.clone()],
                0,
                &[],
                0,
                false,
            ),
        ),
        (
            "rgb16",
            make_png!(
                4,
                2,
                16,
                2,
                &[rgb16_row.clone(), rgb16_row.clone()],
                0,
                &[],
                0,
                false,
            ),
        ),
        (
            "gray-trns",
            make_png!(
                4,
                2,
                8,
                0,
                &gray_rows,
                0,
                &[(b"tRNS", vec![0, 3])],
                0,
                false,
            ),
        ),
        (
            "interlaced-gray",
            make_png!(
                8,
                8,
                8,
                0,
                &adam7_rows(8, 8, &gray_pixels),
                1,
                &[],
                0,
                false,
            ),
        ),
        (
            "interlaced-rgb",
            make_png!(8, 8, 8, 2, &adam7_rows(8, 8, &rgb_pixels), 1, &[], 0, false),
        ),
        (
            "truncated-iend",
            make_png!(4, 2, 8, 0, &gray_rows, 0, &[], 10, false),
        ),
        (
            "wrong-crc",
            make_png!(4, 2, 8, 0, &gray_rows, 0, &[], 0, true),
        ),
        ("zero-bytes", Vec::new()),
        ("bad-signature", b"not a png at all".to_vec()),
    ]
}

fn encode_decoded(texture: &DecodedHeightTexture) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, texture.width as u32);
    push_u32(&mut out, texture.height as u32);
    push_u32(&mut out, texture.pixels.len() as u32);
    out.extend_from_slice(&texture.pixels);
    push_u32(&mut out, texture.rgb.len() as u32);
    out.extend_from_slice(&texture.rgb);
    push_u32(&mut out, u32::from(texture.has_color()));
    out
}

#[test]
fn slice3_decode_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    for (name, bytes) in cases() {
        let expected = run_probe(&probe, &["s3_is_png".into()], &bytes);
        let mut actual = Vec::new();
        push_u32(&mut actual, u32::from(is_png(&bytes)));
        assert_eq!(actual, expected, "{name}: is_png");

        let expected = run_probe(&probe, &["s3_decodable".into()], &bytes);
        let mut actual = Vec::new();
        push_u32(&mut actual, u32::from(is_decodable_8bit_png(&bytes)));
        assert_eq!(actual, expected, "{name}: is_decodable_8bit_png");

        let expected = run_probe(&probe, &["s3_gray".into()], &bytes);
        let mut actual = Vec::new();
        match decode_png(&bytes) {
            Some(img) => {
                push_u32(&mut actual, 1);
                push_u32(&mut actual, img.cols as u32);
                push_u32(&mut actual, img.rows as u32);
                push_u32(&mut actual, img.buf.len() as u32);
                actual.extend_from_slice(&img.buf);
            }
            None => push_u32(&mut actual, 0),
        }
        assert_eq!(actual, expected, "{name}: decode_png");

        let expected = run_probe(&probe, &["s3_colored".into()], &bytes);
        let mut actual = Vec::new();
        match decode_colored_png(&bytes) {
            Some(img) => {
                push_u32(&mut actual, 1);
                push_u32(&mut actual, img.cols as u32);
                push_u32(&mut actual, img.rows as u32);
                push_u32(&mut actual, img.bytes_per_pixel as u32);
                push_u32(&mut actual, img.buf.len() as u32);
                actual.extend_from_slice(&img.buf);
            }
            None => push_u32(&mut actual, 0),
        }
        assert_eq!(actual, expected, "{name}: decode_colored_png");

        let expected = run_probe(&probe, &["s3_decode_height".into()], &bytes);
        let layer = TextureDisplacementLayer {
            image_data: Some(LayerImage::new(bytes)),
            ..TextureDisplacementLayer::default()
        };
        let texture = decode_height_texture(&layer);
        assert_eq!(
            encode_decoded(&texture),
            expected,
            "{name}: decode_height_texture"
        );
    }
}
