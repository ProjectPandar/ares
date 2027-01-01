use super::common::*;
use super::slice3_image::make_texture;
use ares_core::texture_displacement::{
    LayerImage, PrintableColor, TextureDisplacementLayer, mix_targets, pick_mixes, rank_mixes,
};

fn push_entries(out: &mut Vec<u8>, entries: &[PrintableColor]) {
    push_u32(out, entries.len() as u32);
    for e in entries {
        for x in e.rgb {
            push_f32(out, x);
        }
        push_i32(out, e.a);
        push_i32(out, e.b);
        push_i32(out, e.num);
        push_i32(out, e.den);
    }
}

#[test]
fn slice3_palette_matches_probe() {
    let Some(probe) = probe() else { return };
    let filaments = [
        [0.8f32, 0.1, 0.1],
        [0.1, 0.7, 0.2],
        [0.1, 0.2, 0.8],
        [0.85, 0.85, 0.8],
    ];
    let png = make_texture(37, 53, true);
    let layer = TextureDisplacementLayer {
        image_data: Some(LayerImage::new(png.clone())),
        color_enabled: true,
        ..Default::default()
    };
    let layers = vec![layer];
    for (name, limit, mix_count, free_slots) in
        [("eight mixes", 28, 8, 28), ("two free slots", 28, 8, 2)]
    {
        let mut input = Vec::new();
        push_u32(&mut input, filaments.len() as u32);
        for f in &filaments {
            for x in f {
                push_f32(&mut input, *x);
            }
        }
        push_u32(&mut input, layers.len() as u32);
        push_u32(&mut input, png.len() as u32);
        input.extend_from_slice(&png);
        push_u32(&mut input, 1);
        push_i32(&mut input, limit);
        push_i32(&mut input, mix_count);
        push_i32(&mut input, free_slots);
        let expected = run_probe(&probe, &["s4_palette".into()], &input);
        let targets = mix_targets(&layers);
        let mut actual = Vec::new();
        push_u32(&mut actual, targets.len() as u32);
        for t in &targets {
            for x in t.lab {
                push_f32(&mut actual, x);
            }
            push_f32(&mut actual, t.weight);
        }
        let ranking = rank_mixes(&filaments, &targets, limit);
        push_entries(&mut actual, &ranking);
        let picked = pick_mixes(&ranking, mix_count, free_slots, |_| false);
        push_entries(&mut actual, &picked);
        if actual != expected {
            let first = actual
                .iter()
                .zip(&expected)
                .position(|(a, b)| a != b)
                .unwrap_or(actual.len());
            let end = (first + 16).min(actual.len());
            panic!(
                "{name}: differs at {first}: actual {:?} expected {:?}",
                &actual[first..end],
                &expected[first..end.min(expected.len())]
            );
        }
    }
}
