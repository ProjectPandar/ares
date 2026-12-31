use super::common::*;
use ares_core::texture_bake::IndexedTriangleSet;
use ares_core::texture_displacement::{
    BuildTextureDisplacementRequest, FacetsAnnotation, PrintableColor, TextureBakeStats,
    TextureColorRequest, TextureDisplacementFacetsData, TextureDisplacementLayer,
    TextureDisplacementOptions, TextureProjectionMethod, Transform3d, build_texture_displacement,
    make_palette, make_palette_quantizer, texture_color_palette,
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

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut input = kind.to_vec();
    input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&input).to_be_bytes());
    out
}

fn png_rgb(width: usize, height: usize, pixels: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..height {
        raw.push(0);
        raw.extend_from_slice(&pixels[y * width * 3..(y + 1) * width * 3]);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0usize;
    loop {
        let end = (offset + 65_535).min(raw.len());
        let chunk = &raw[offset..end];
        let last = end == raw.len();
        zlib.push(u8::from(last));
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
        offset = end;
        if last {
            break;
        }
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

fn photo_texture() -> Vec<u8> {
    let (w, h) = (37usize, 53usize);
    let mut pixels = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 3;
            pixels[i] = ((x * 13 + y * 7 + x * y) % 256) as u8;
            pixels[i + 1] = ((x * 5 + y * 11 + 17) % 256) as u8;
            pixels[i + 2] = ((x * 3 + y * 19 + 41) % 256) as u8;
        }
    }
    png_rgb(w, h, &pixels)
}

fn flat_texture() -> Vec<u8> {
    let (w, h) = (8usize, 8usize);
    let mut pixels = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 3;
            let (r, g, b) = if x < 4 { (220, 30, 30) } else { (30, 60, 220) };
            pixels[i] = r;
            pixels[i + 1] = g;
            pixels[i + 2] = b;
        }
    }
    png_rgb(w, h, &pixels)
}

fn box_mesh(size: f32) -> IndexedTriangleSet {
    let s = size;
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [s, 0.0, 0.0],
        [s, s, 0.0],
        [0.0, s, 0.0],
        [0.0, 0.0, s],
        [s, 0.0, s],
        [s, s, s],
        [0.0, s, s],
    ];
    let indices = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    IndexedTriangleSet { vertices, indices }
}

fn layer(png: &[u8]) -> TextureDisplacementLayer {
    TextureDisplacementLayer {
        slot: 0,
        image_data: Some(png.to_vec()),
        depth_mm: 2.0,
        tiling_scale: 40.0,
        projection_method: TextureProjectionMethod::Triplanar,
        color_enabled: true,
        ..Default::default()
    }
}

fn write_mesh(out: &mut Vec<u8>, mesh: &IndexedTriangleSet) {
    push_u32(out, mesh.vertices.len() as u32);
    for v in &mesh.vertices {
        for x in v {
            push_f32(out, *x);
        }
    }
    push_u32(out, mesh.indices.len() as u32);
    for t in &mesh.indices {
        for x in t {
            push_u32(out, *x);
        }
    }
}

fn push_palette(out: &mut Vec<u8>, palette: &[PrintableColor]) {
    push_u32(out, palette.len() as u32);
    for e in palette {
        for x in e.rgb {
            push_f32(out, x);
        }
        push_i32(out, e.a);
        push_i32(out, e.b);
        push_i32(out, e.num);
        push_i32(out, e.den);
    }
}

struct ColorCase<'a> {
    mesh: &'a IndexedTriangleSet,
    layers: &'a [TextureDisplacementLayer],
    options: &'a TextureDisplacementOptions,
    palette: &'a [PrintableColor],
    palette_pure: &'a [PrintableColor],
    despeckle: i32,
    min_area: f32,
}

fn probe_input(case: &ColorCase<'_>, paint: &[Vec<(u32, String)>; 8]) -> Vec<u8> {
    let mut out = Vec::new();
    write_mesh(&mut out, case.mesh);
    for entries in paint {
        push_u32(&mut out, entries.len() as u32);
        for (tri, text) in entries {
            push_u32(&mut out, *tri);
            push_u32(&mut out, text.len() as u32);
            out.extend_from_slice(text.as_bytes());
        }
    }
    push_u32(&mut out, case.layers.len() as u32);
    for layer in case.layers {
        let png = layer.image_data.as_ref().unwrap();
        push_u32(&mut out, png.len() as u32);
        out.extend_from_slice(png);
        push_i32(&mut out, layer.slot);
        push_f32(&mut out, layer.depth_mm);
        push_f32(&mut out, layer.midlevel);
        push_u32(&mut out, u32::from(layer.invert));
        push_f32(&mut out, layer.tiling_scale);
        push_f32(&mut out, layer.rotation_deg);
        push_f32(&mut out, layer.offset[0]);
        push_f32(&mut out, layer.offset[1]);
        push_u32(&mut out, u32::from(layer.tile_enabled));
        push_u32(&mut out, layer.tile_method as u32);
        push_u32(&mut out, layer.projection_method as u32);
        for v in layer.view_project_right {
            push_f32(&mut out, v);
        }
        for v in layer.view_project_up {
            push_f32(&mut out, v);
        }
        push_u32(&mut out, u32::from(layer.view_project_projective));
        for m in layer.view_project_matrix {
            push_f32(&mut out, m);
        }
        push_u32(&mut out, layer.blend_mode as u32);
        push_u32(&mut out, u32::from(layer.color_enabled));
        push_f32(&mut out, layer.smoothing);
        push_f32(&mut out, layer.preview_adjust.brightness);
        push_f32(&mut out, layer.preview_adjust.contrast);
        push_f32(&mut out, layer.preview_adjust.sharpness);
        push_f32(&mut out, layer.preview_adjust.blur);
        push_f32(&mut out, layer.preview_adjust.hue_deg);
    }
    push_u32(&mut out, u32::from(case.options.v2_regularize));
    push_u32(&mut out, u32::from(case.options.v2_relocate));
    push_u32(&mut out, u32::from(case.options.v2_flip_edges));
    push_f32(&mut out, case.options.v2_refine_mm);
    push_i32(&mut out, case.options.v2_max_triangles_k);
    push_f32(&mut out, 0.0);
    let cm = Transform3d::IDENTITY.to_column_major();
    for row in 0..4 {
        for col in 0..4 {
            out.extend_from_slice(&cm[col * 4 + row].to_le_bytes());
        }
    }
    push_u32(&mut out, 0);
    for _ in 0..3 {
        out.extend_from_slice(&0.0f64.to_le_bytes());
    }
    push_u32(&mut out, 1);
    push_palette(&mut out, case.palette);
    push_u32(&mut out, u32::from(!case.palette_pure.is_empty()));
    if !case.palette_pure.is_empty() {
        push_palette(&mut out, case.palette_pure);
    }
    push_i32(&mut out, case.despeckle);
    push_f32(&mut out, case.min_area);
    out
}

fn build_output_bytes(
    mesh: &IndexedTriangleSet,
    stats: &TextureBakeStats,
    color: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    write_mesh(&mut out, mesh);
    out.extend_from_slice(&(stats.triangles_refined as u64).to_le_bytes());
    out.extend_from_slice(&(stats.triangles_budget as u64).to_le_bytes());
    push_u32(&mut out, u32::from(stats.budget_limited));
    push_u32(&mut out, color.len() as u32);
    out.extend_from_slice(color);
    out
}

fn run_case(probe: &Path, name: &str, png: Vec<u8>, filaments: &[[f32; 3]], flags: (bool, bool)) {
    let (mixing, simplified) = flags;
    let mesh = box_mesh(80.0);
    let layers = vec![layer(&png)];
    let options = TextureDisplacementOptions {
        pipeline_v2: true,
        v2_refine_mm: if simplified { 4.0 } else { 6.0 },
        v2_max_triangles_k: if simplified { 1 } else { 0 },
        ..Default::default()
    };
    let palette = texture_color_palette(filaments, &layers, mixing, 2, 3);
    if mixing && name != "flat pure" {
        assert!(
            palette.len() > filaments.len(),
            "{name}: expected mixes in palette"
        );
    }
    let pure = make_palette(filaments, &[]);
    let quantizer = make_palette_quantizer(&palette).unwrap();
    let pure_quantizer = make_palette_quantizer(&pure).unwrap();
    let mut paint: [Vec<(u32, String)>; 8] = std::array::from_fn(|_| Vec::new());
    paint[0] = vec![(2, "4".to_owned()), (3, "4".to_owned())];
    let input = probe_input(
        &ColorCase {
            mesh: &mesh,
            layers: &layers,
            options: &options,
            palette: &palette,
            palette_pure: if analyze_flat(&layers) { &pure } else { &[] },
            despeckle: 2,
            min_area: 0.5,
        },
        &paint,
    );
    let expected = run_probe(probe, &["s4_build".into()], &input);
    let facets = TextureDisplacementFacetsData {
        slots: std::array::from_fn(|slot| {
            if slot == 0 {
                FacetsAnnotation::from_triangle_strings(
                    paint[0]
                        .iter()
                        .map(|(triangle, text)| (*triangle as usize, text.clone())),
                )
            } else {
                FacetsAnnotation::default()
            }
        }),
    };
    let quantize = |rgb: [f32; 3]| quantizer.quantize(rgb);
    let quantize_pure = |rgb: [f32; 3]| pure_quantizer.quantize(rgb);
    let mut out_color = Vec::new();
    let mut stats = TextureBakeStats::default();
    let mut request = BuildTextureDisplacementRequest {
        mesh: &mesh,
        layers: &layers,
        facets: &facets,
        options: &options,
        volume_to_world: &Transform3d::IDENTITY,
        resting_drop: 0.0,
        anchor: None,
        color: Some(TextureColorRequest {
            quantize: &quantize,
            quantize_pure: if analyze_flat(&layers) {
                Some(&quantize_pure)
            } else {
                None
            },
            despeckle_passes: 2,
            min_color_region_mm2: 0.5,
            out_triangle: Some(&mut out_color),
        }),
        stats: Some(&mut stats),
        progress: None,
    };
    let result = build_texture_displacement(&mut request);
    if simplified {
        assert!(stats.budget_limited, "{name}: expected simplification");
    }
    let actual = build_output_bytes(&result, &stats, &out_color);
    if actual != expected {
        let first = actual
            .iter()
            .zip(&expected)
            .position(|(a, b)| a != b)
            .unwrap_or(actual.len().min(expected.len()));
        let end = (first + 16).min(actual.len());
        panic!(
            "{name}: differs actual {} expected {} first {first}: actual {:?} expected {:?}",
            actual.len(),
            expected.len(),
            &actual[first..end],
            &expected[first..end.min(expected.len())]
        );
    }
}

fn analyze_flat(layers: &[TextureDisplacementLayer]) -> bool {
    ares_core::texture_displacement::analyze_texture_detail(&layers[0]).flat_colors
}

#[test]
fn slice3_color_matches_probe() {
    let Some(probe) = probe() else { return };
    let filaments = [
        [1.0f32, 0.1, 0.1],
        [0.1, 0.8, 0.1],
        [0.1, 0.1, 0.9],
        [0.9, 0.9, 0.9],
    ];
    let photo = photo_texture();
    let flat = flat_texture();
    run_case(
        &probe,
        "photo no mixes",
        photo.clone(),
        &filaments,
        (false, false),
    );
    run_case(
        &probe,
        "photo mixes",
        photo.clone(),
        &filaments,
        (true, false),
    );
    run_case(
        &probe,
        "photo simplified",
        photo.clone(),
        &filaments,
        (true, true),
    );
    run_case(&probe, "flat pure", flat.clone(), &filaments, (true, false));
}
