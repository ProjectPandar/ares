//! Texture colour palette, mix ranking and quantizer
//! (`GLGizmoTextureDisplacement.cpp:320-400, 5855-6113`, `ColorSpaceConvert.cpp:148-215`).

mod math;

pub use math::{PREFER_PURE_DE, PaletteQuantizer};

use super::{
    DecodedHeightTexture, TextureDisplacementLayer, analyze_texture_detail, decode_height_texture,
};

pub(crate) const MAX_FILAMENT_STATES: i32 = 32;
const MIX_TARGET_SAMPLES: usize = 1 << 20;
const MIX_TARGET_BINS: usize = 256;
const MIN_MIX_GAIN: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PrintableColor {
    pub rgb: [f32; 3],
    pub a: i32,
    pub b: i32,
    pub num: i32,
    pub den: i32,
}

impl PrintableColor {
    pub fn is_mix(&self) -> bool {
        self.a != self.b
    }

    pub fn a_percent(&self) -> i32 {
        (100.0 * f64::from(self.num) / f64::from(self.den)).round() as i32
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MixTarget {
    pub lab: [f32; 3],
    pub weight: f32,
}

pub fn make_palette(filaments: &[[f32; 3]], mixes: &[PrintableColor]) -> Vec<PrintableColor> {
    let mut out = Vec::with_capacity(filaments.len() + mixes.len());
    for (i, rgb) in filaments.iter().enumerate() {
        out.push(PrintableColor {
            rgb: *rgb,
            a: i as i32,
            b: i as i32,
            num: 1,
            den: 1,
        });
    }
    out.extend_from_slice(mixes);
    out
}

pub fn palette_filaments(
    palette: &[PrintableColor],
    triangle_color: &[u8],
    slot_for_mix: impl Fn(&PrintableColor) -> i32,
) -> Vec<i32> {
    let mut used = vec![false; palette.len()];
    for &v in triangle_color {
        if v > 0 && usize::from(v) <= palette.len() {
            used[usize::from(v) - 1] = true;
        }
    }
    palette
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            if !entry.is_mix() {
                entry.a
            } else if used[i] {
                let slot = slot_for_mix(entry);
                if slot >= 0 {
                    slot
                } else if entry.num * 2 >= entry.den {
                    entry.a
                } else {
                    entry.b
                }
            } else {
                -1
            }
        })
        .collect()
}

pub fn mix_targets(layers: &[TextureDisplacementLayer]) -> Vec<MixTarget> {
    let mut per_layer = Vec::new();
    for layer in layers {
        if !layer.color_enabled || layer.empty() || analyze_texture_detail(layer).flat_colors {
            continue;
        }
        let mut raw = layer.clone();
        raw.smoothing = 0.0;
        let tex: DecodedHeightTexture = decode_height_texture(&raw);
        if !tex.has_color() {
            continue;
        }
        #[derive(Clone, Copy)]
        struct Bin {
            r: f64,
            g: f64,
            b: f64,
            n: u32,
        }
        let mut bins = vec![
            Bin {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                n: 0
            };
            16 * 16 * 16
        ];
        let npx = tex.width as usize * tex.height as usize;
        let stride = (npx / MIX_TARGET_SAMPLES).max(1);
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut sampled = 0usize;
        let mut start = 0usize;
        while start < npx {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let i = start + ((u64::from((state >> 32) as u32) * stride as u64) >> 32) as usize;
            if i >= npx {
                break;
            }
            let px = &tex.rgb[i * 3..i * 3 + 3];
            let index =
                (px[0] >> 4) as usize * 256 + (px[1] >> 4) as usize * 16 + (px[2] >> 4) as usize;
            let bin = &mut bins[index];
            bin.r += f64::from(px[0]);
            bin.g += f64::from(px[1]);
            bin.b += f64::from(px[2]);
            bin.n += 1;
            sampled += 1;
            start += stride;
        }
        let mut targets = Vec::new();
        for bin in bins {
            if bin.n > 0 {
                let inv = 1.0 / (255.0 * f64::from(bin.n));
                targets.push(MixTarget {
                    lab: math::srgb_to_lab([
                        (bin.r * inv) as f32,
                        (bin.g * inv) as f32,
                        (bin.b * inv) as f32,
                    ]),
                    weight: (f64::from(bin.n) / sampled as f64) as f32,
                });
            }
        }
        per_layer.push(targets);
    }
    let mut out = Vec::new();
    let layer_count = per_layer.len() as f32;
    for mut targets in per_layer {
        for target in &mut targets {
            target.weight /= layer_count;
            out.push(*target);
        }
    }
    if out.len() > MIX_TARGET_BINS {
        out.sort_by(|l, r| {
            r.weight
                .partial_cmp(&l.weight)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out.truncate(MIX_TARGET_BINS);
    }
    out
}

fn add_pair_candidates(hex: &[String], i: i32, j: i32, candidates: &mut Vec<PrintableColor>) {
    for den in 2..=6 {
        for num in 1..den {
            if gcd(num, den) != 1 {
                continue;
            }
            let entry = PrintableColor {
                rgb: [0.0; 3],
                a: i,
                b: j,
                num,
                den,
            };
            let percent = entry.a_percent();
            let blended = crate::filament_mixer::blend_color_multi(
                [hex[i as usize].as_str(), hex[j as usize].as_str()],
                [percent, 100 - percent],
            );
            let Some(rgb) = math::hex_to_color(&blended) else {
                continue;
            };
            let mut entry = entry;
            entry.rgb = rgb;
            candidates.push(entry);
        }
    }
}

fn candidate_gain(
    c: usize,
    targets: &[MixTarget],
    dist: &[f32],
    current: &[f32],
    pure_d: &[f32],
) -> f64 {
    let mut gain = 0.0f64;
    for (t, target) in targets.iter().enumerate() {
        let d = dist[c * targets.len() + t];
        if d < current[t] && d <= pure_d[t] - PREFER_PURE_DE {
            gain += f64::from(target.weight) * f64::from(current[t] - d);
        }
    }
    gain
}

pub fn rank_mixes(
    filaments: &[[f32; 3]],
    targets: &[MixTarget],
    limit: i32,
) -> Vec<PrintableColor> {
    let n = filaments.len() as i32;
    if n < 2 || targets.is_empty() || limit <= 0 {
        return Vec::new();
    }
    let hex: Vec<String> = filaments
        .iter()
        .map(|rgb| math::color_to_hex(*rgb))
        .collect();
    let mut candidates = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            add_pair_candidates(&hex, i, j, &mut candidates);
        }
    }
    let filament_lab: Vec<[f32; 3]> = filaments
        .iter()
        .map(|rgb| math::srgb_to_lab(*rgb))
        .collect();
    let de = |l: [f32; 3], r: [f32; 3]| math::delta_e00(l, r);
    let mut pure_d = vec![f32::MAX; targets.len()];
    for (t, target) in targets.iter().enumerate() {
        for lab in &filament_lab {
            pure_d[t] = pure_d[t].min(de(target.lab, *lab));
        }
    }
    let mut dist = vec![0.0f32; candidates.len() * targets.len()];
    for (c, candidate) in candidates.iter().enumerate() {
        let lab = math::srgb_to_lab(candidate.rgb);
        for (t, target) in targets.iter().enumerate() {
            dist[c * targets.len() + t] = de(target.lab, lab);
        }
    }
    let mut current = pure_d.clone();
    let mut taken = vec![false; candidates.len()];
    let mut out = Vec::new();
    let counts = |c: usize, t: usize, current: &[f32], pure_d: &[f32]| {
        let d = dist[c * targets.len() + t];
        d < current[t] && d <= pure_d[t] - PREFER_PURE_DE
    };
    while (out.len() as i32) < limit {
        let mut best = candidates.len();
        let mut best_gain = 0.0f64;
        for (c, &is_taken) in taken.iter().enumerate() {
            if is_taken {
                continue;
            }
            let gain = candidate_gain(c, targets, &dist, &current, &pure_d);
            if gain > best_gain {
                best_gain = gain;
                best = c;
            }
        }
        if best == candidates.len() || best_gain < f64::from(MIN_MIX_GAIN) {
            break;
        }
        taken[best] = true;
        out.push(candidates[best]);
        for t in 0..targets.len() {
            if counts(best, t, &current, &pure_d) {
                current[t] = dist[best * targets.len() + t];
            }
        }
    }
    out
}

pub fn pick_mixes(
    ranking: &[PrintableColor],
    count: i32,
    mut free_slots: i32,
    reusable: impl Fn(&PrintableColor) -> bool,
) -> Vec<PrintableColor> {
    let mut out = Vec::new();
    for &entry in ranking {
        if out.len() as i32 >= count {
            break;
        }
        if reusable(&entry) {
            out.push(entry);
        } else if free_slots > 0 {
            out.push(entry);
            free_slots -= 1;
        }
    }
    out
}

pub fn make_palette_quantizer(palette: &[PrintableColor]) -> Option<PaletteQuantizer> {
    (!palette.is_empty()).then(|| PaletteQuantizer::new(palette))
}

pub fn texture_color_palette(
    filaments: &[[f32; 3]],
    layers: &[TextureDisplacementLayer],
    color_mix_enabled: bool,
    color_mix_count: i32,
    free_slots: i32,
) -> Vec<PrintableColor> {
    let mut filaments = filaments.to_vec();
    if filaments.len() > MAX_FILAMENT_STATES as usize {
        filaments.truncate(MAX_FILAMENT_STATES as usize);
    }
    let mixes = if color_mix_enabled && !filaments.is_empty() {
        let ranking = rank_mixes(
            &filaments,
            &mix_targets(layers),
            MAX_FILAMENT_STATES - filaments.len() as i32,
        );
        pick_mixes(&ranking, color_mix_count.max(0), free_slots.max(0), |_| {
            false
        })
    } else {
        Vec::new()
    };
    make_palette(&filaments, &mixes)
}

fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.abs()
}
