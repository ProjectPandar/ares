use super::common::*;
use ares_core::texture_bake::IndexedTriangleSet;
use ares_core::texture_displacement::{
    LayerImage, TextureAdjustments, TextureDisplacementLayer, Transform3d, analyze_texture_detail,
    decode_height_texture, height_texture_has_color, recommend_v2_resolution,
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

pub(super) fn make_texture(width: usize, height: usize, color: bool) -> Vec<u8> {
    let mut rows = Vec::with_capacity(height);
    for y in 0..height {
        let mut row = Vec::new();
        for x in 0..width {
            let r = ((x * 13 + y * 7 + x * y) % 256) as u8;
            let g = ((x * 5 + y * 11 + 17) % 256) as u8;
            let b = ((x * 3 + y * 19 + 41) % 256) as u8;
            if color {
                row.extend_from_slice(&[r, g, b]);
            } else {
                row.push(((x * 13 + y * 7 + x * y) % 256) as u8);
            }
        }
        rows.push(row);
    }
    let mut raw = Vec::new();
    for row in &rows {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, if color { 2 } else { 0 }, 0, 0, 0]);
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

fn bits_f32(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn decode_bytes(texture: &ares_core::texture_displacement::DecodedHeightTexture) -> Vec<u8> {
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

fn detail_bytes(detail: &ares_core::texture_displacement::TextureDetail) -> Vec<u8> {
    let mut out = Vec::new();
    for value in [
        detail.mean_gradient,
        detail.sharp_fraction,
        detail.pixels_per_edge,
        detail.flat_share,
    ] {
        out.extend_from_slice(&value.to_bits().to_le_bytes());
    }
    push_u32(&mut out, u32::from(detail.flat_colors));
    out
}

#[test]
fn slice3_image_ops_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let textures = [
        ("4x4", make_texture(4, 4, false)),
        ("37x53", make_texture(37, 53, true)),
        ("512x512", make_texture(512, 512, false)),
    ];
    let cases = [
        (0.0f32, TextureAdjustments::default()),
        (
            0.35,
            TextureAdjustments {
                brightness: 0.2,
                contrast: 0.15,
                sharpness: 0.4,
                blur: 0.2,
                hue_deg: 45.0,
            },
        ),
        (
            1.0,
            TextureAdjustments {
                brightness: -0.3,
                contrast: -0.2,
                sharpness: 1.0,
                blur: 1.0,
                hue_deg: -90.0,
            },
        ),
    ];
    for (name, bytes) in &textures {
        for (smoothing, adjust) in &cases {
            let args = vec![
                "s3_decode_height".into(),
                bits_f32(*smoothing),
                bits_f32(adjust.brightness),
                bits_f32(adjust.contrast),
                bits_f32(adjust.sharpness),
                bits_f32(adjust.blur),
                bits_f32(adjust.hue_deg),
            ];
            let expected = run_probe(&probe, &args, bytes);
            let layer = TextureDisplacementLayer {
                image_data: Some(LayerImage::new(bytes.clone())),
                smoothing: *smoothing,
                preview_adjust: adjust.clone(),
                ..TextureDisplacementLayer::default()
            };
            let texture = decode_height_texture(&layer);
            assert_eq!(
                height_texture_has_color(&layer),
                texture.has_color(),
                "{name} has_color"
            );
            assert_eq!(
                decode_bytes(&texture),
                expected,
                "{name} smoothing={smoothing} adjust={adjust:?}"
            );

            let mut args = vec!["s3_detail".into()];
            for value in [
                *smoothing,
                adjust.brightness,
                adjust.contrast,
                adjust.sharpness,
                adjust.blur,
                adjust.hue_deg,
            ] {
                args.push(bits_f32(value));
            }
            let expected = run_probe(&probe, &args, bytes);
            let detail = analyze_texture_detail(&layer);
            assert_eq!(
                detail_bytes(&detail),
                expected,
                "{name} detail smoothing={smoothing} adjust={adjust:?}"
            );
        }
    }
}

#[test]
fn slice3_v2_resolution_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let mesh = IndexedTriangleSet {
        vertices: vec![
            [0.0, 0.0, 0.0],
            [20.0, 0.0, 0.0],
            [20.0, 15.0, 0.0],
            [0.0, 15.0, 8.0],
        ],
        indices: Vec::new(),
    };
    let textures = [make_texture(4, 4, false), make_texture(37, 53, true)];
    let layer_specs = [(0, 12.5f32), (1, 7.25f32)];
    for transform in [Transform3d::IDENTITY, Transform3d::IDENTITY] {
        let mut input = Vec::new();
        push_u32(&mut input, mesh.vertices.len() as u32);
        for v in &mesh.vertices {
            for value in v {
                push_f32(&mut input, *value);
            }
        }
        push_u32(&mut input, layer_specs.len() as u32);
        for &(texture_index, tiling_scale) in &layer_specs {
            push_u32(&mut input, textures[texture_index].len() as u32);
            input.extend_from_slice(&textures[texture_index]);
            push_f32(&mut input, tiling_scale);
        }
        push_u32(&mut input, 1);
        let column_major = transform.to_column_major();
        for row in 0..4 {
            for column in 0..4 {
                input.extend_from_slice(&column_major[column * 4 + row].to_le_bytes());
            }
        }
        let expected = run_probe(&probe, &["s3_v2_resolution".into()], &input);
        let layers: Vec<TextureDisplacementLayer> = layer_specs
            .iter()
            .map(|&(texture_index, tiling_scale)| TextureDisplacementLayer {
                image_data: Some(LayerImage::new(textures[texture_index].clone())),
                tiling_scale,
                ..TextureDisplacementLayer::default()
            })
            .collect();
        let resolution = recommend_v2_resolution(&mesh, &layers, &transform);
        let mut actual = Vec::new();
        actual.extend_from_slice(&resolution.edge_mm.to_bits().to_le_bytes());
        push_u32(&mut actual, resolution.budget_k as u32);
        actual.extend_from_slice(&resolution.texel_mm.to_bits().to_le_bytes());
        actual.extend_from_slice(&resolution.pixels_per_edge.to_bits().to_le_bytes());
        push_u32(&mut actual, u32::from(resolution.budget_bound));
        assert_eq!(actual, expected, "recommend_v2_resolution");
    }
}
