//! Exact OpenCV 8-bit BGR↔Lab and k-means++ paths used by `ObjColorUtils`.

use super::tables::{LAB_SHIFT, LAB_SHIFT2, LUT_BASE, MIN_AB_VALUE, Tables, tables};

fn descale(value: i32, shift: u32) -> i32 {
    (value + (1 << (shift - 1))) >> shift
}

/// `RGB2Lab_b` scalar path for `COLOR_BGR2Lab`.
pub(super) fn bgr_to_lab(src: [u8; 3]) -> [u8; 3] {
    let t: &Tables = tables();
    let r = i32::from(t.gamma[usize::from(src[0])]);
    let g = i32::from(t.gamma[usize::from(src[1])]);
    let b = i32::from(t.gamma[usize::from(src[2])]);
    let c = &t.coeffs_rgb_to_lab;
    let fx = i32::from(
        t.cbrt[descale(r * c[0] + g * c[1] + b * c[2], LAB_SHIFT).clamp(0, 3071) as usize],
    );
    let fy = i32::from(
        t.cbrt[descale(r * c[3] + g * c[4] + b * c[5], LAB_SHIFT).clamp(0, 3071) as usize],
    );
    let fz = i32::from(
        t.cbrt[descale(r * c[6] + g * c[7] + b * c[8], LAB_SHIFT).clamp(0, 3071) as usize],
    );
    const L_SCALE: i32 = (116 * 255 + 50) / 100;
    const L_SHIFT: i32 = -((16 * 255 * (1 << LAB_SHIFT2) + 50) / 100);
    let l = descale(L_SCALE * fy + L_SHIFT, LAB_SHIFT2);
    let a = descale(500 * (fx - fy) + 128 * (1 << LAB_SHIFT2), LAB_SHIFT2);
    let b = descale(200 * (fy - fz) + 128 * (1 << LAB_SHIFT2), LAB_SHIFT2);
    [saturate(l), saturate(a), saturate(b)]
}

fn saturate(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// `Lab2RGBinteger` path (`COLOR_Lab2BGR`); returns bytes in `[B, G, R]`.
pub(super) fn lab_to_bgr(src: [u8; 3]) -> [u8; 3] {
    let t = tables();
    let ll = usize::from(src[0]);
    let y = i32::from(t.lab_to_yf[ll][0]);
    let ify = i32::from(t.lab_to_yf[ll][1]);
    let adiv = ((5 * i32::from(src[1]) * 53_687 + (1 << 7)) >> 13) - 128 * LUT_BASE / 500;
    let bdiv = ((i32::from(src[2]) * 41_943 + (1 << 4)) >> 9) - 128 * LUT_BASE / 200 + 1;
    let x = t.ab_to_xz[(ify + adiv - MIN_AB_VALUE) as usize];
    let z = t.ab_to_xz[(ify - bdiv - MIN_AB_VALUE) as usize];
    let c = &t.coeffs_lab_to_rgb;
    const SHIFT: u32 = LAB_SHIFT + (14 - 12);
    let mut out = [0_u8; 3];
    // Lab2RGBinteger writes dst[0] = bo, dst[1] = go, dst[2] = ro.
    for (index, slot) in out.iter_mut().enumerate() {
        let row = 2 - index;
        let scaled = descale(
            c[row * 3] * x + c[row * 3 + 1] * y + c[row * 3 + 2] * z,
            SHIFT,
        )
        .clamp(0, 4095);
        *slot = t.inv_gamma[scaled as usize] as u8;
    }
    out
}

pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    pub(crate) fn new() -> Self {
        Self { state: 0xffff_ffff }
    }

    fn next(&mut self) -> u32 {
        let current = self.state;
        let next = (u64::from(current as u32))
            .wrapping_mul(4_164_903_690)
            .wrapping_add(current >> 32);
        self.state = next;
        next as u32
    }

    fn unsigned(&mut self) -> u32 {
        self.next()
    }

    fn double(&mut self) -> f64 {
        let high = self.next();
        let low = self.next();
        (u64::from(high) << 32 | u64::from(low)) as f64 * 5.421_010_862_427_522e-20
    }
}

fn distance(left: &[f32; 3], right: &[f32; 3]) -> f32 {
    let mut sum = 0.0_f32;
    for index in 0..3 {
        let diff = left[index] - right[index];
        sum += diff * diff;
    }
    sum
}

fn pick_center(dist: &[f32], p: &mut f64) -> usize {
    let n = dist.len();
    let mut ci = 0;
    while ci < n - 1 {
        *p -= f64::from(dist[ci]);
        if *p <= 0.0 {
            break;
        }
        ci += 1;
    }
    ci
}

fn random_centers(data: &[[f32; 3]], k: usize, rng: &mut Rng) -> Vec<[f32; 3]> {
    let n = data.len();
    let mut chosen = vec![0_usize; k];
    chosen[0] = (rng.unsigned() % n as u32) as usize;
    let mut dist = vec![0.0_f32; n];
    let mut tdist = vec![0.0_f32; n];
    let mut tdist2 = vec![0.0_f32; n];
    let mut sum0 = 0.0_f64;
    for (index, value) in dist.iter_mut().enumerate() {
        *value = distance(&data[index], &data[chosen[0]]);
        sum0 += f64::from(*value);
    }
    for chosen_slot in &mut chosen[1..] {
        let mut best_sum = f64::MAX;
        let mut best_center = -1_i32;
        for _ in 0..3 {
            let mut p = rng.double() * sum0;
            let ci = pick_center(&dist, &mut p);
            let mut sum = 0.0_f64;
            for (index, value) in tdist2.iter_mut().enumerate() {
                *value = distance(&data[index], &data[ci]).min(dist[index]);
                sum += f64::from(*value);
            }
            if sum < best_sum {
                best_sum = sum;
                best_center = ci as i32;
                std::mem::swap(&mut tdist, &mut tdist2);
            }
        }
        if best_center < 0 {
            best_center = 0;
        }
        *chosen_slot = best_center as usize;
        sum0 = best_sum;
        std::mem::swap(&mut dist, &mut tdist);
    }
    chosen.into_iter().map(|index| data[index]).collect()
}

pub(super) struct KMeans {
    pub(super) labels: Vec<i32>,
    pub(super) centers: Vec<[f32; 3]>,
    pub(super) compactness: f64,
}

fn accumulate_centers(
    data: &[[f32; 3]],
    labels: &[i32],
    centers: &mut [[f32; 3]],
    counters: &mut [usize],
) {
    for (index, sample) in data.iter().enumerate() {
        let slot = labels[index] as usize;
        for (center, value) in centers[slot].iter_mut().zip(sample) {
            *center += *value;
        }
        counters[slot] += 1;
    }
}

fn max_count_slot(counters: &[usize]) -> usize {
    let mut max_k = 0;
    for (candidate, &count) in counters.iter().enumerate().skip(1) {
        if counters[max_k] < count {
            max_k = candidate;
        }
    }
    max_k
}

fn normalized_center(center: &[f32; 3], count: usize) -> [f32; 3] {
    let scale = 1.0_f32 / count as f32;
    std::array::from_fn(|j| center[j] * scale)
}

fn farthest_sample(data: &[[f32; 3]], labels: &[i32], max_k: i32, normalized: &[f32; 3]) -> usize {
    let mut max_dist = 0.0_f64;
    let mut farthest = 0_usize;
    for (index, sample) in data.iter().enumerate() {
        if labels[index] != max_k {
            continue;
        }
        let dist = f64::from(distance(sample, normalized));
        if max_dist <= dist {
            max_dist = dist;
            farthest = index;
        }
    }
    farthest
}

fn move_sample(centers: &mut [[f32; 3]], max_k: usize, slot: usize, sample: &[f32; 3]) {
    if max_k == slot {
        for (value, sample) in centers[max_k].iter_mut().zip(sample) {
            *value = (*value - *sample) + *sample;
        }
        return;
    }
    let (max_center, slot_center) = if max_k < slot {
        let (left, right) = centers.split_at_mut(slot);
        (&mut left[max_k], &mut right[0])
    } else {
        let (left, right) = centers.split_at_mut(max_k);
        (&mut right[0], &mut left[slot])
    };
    for ((max, slot), sample) in max_center.iter_mut().zip(slot_center).zip(sample) {
        *max -= *sample;
        *slot += *sample;
    }
}

fn fill_empty_clusters(
    data: &[[f32; 3]],
    k: usize,
    labels: &mut [i32],
    centers: &mut [[f32; 3]],
    counters: &mut [usize],
) {
    for slot in 0..k {
        if counters[slot] != 0 {
            continue;
        }
        let max_k = max_count_slot(counters);
        let normalized = normalized_center(&centers[max_k], counters[max_k]);
        let farthest = farthest_sample(data, labels, max_k as i32, &normalized);
        counters[max_k] -= 1;
        counters[slot] += 1;
        labels[farthest] = slot as i32;
        move_sample(centers, max_k, slot, &data[farthest]);
    }
}

fn normalize_centers(
    iter: usize,
    centers: &mut [[f32; 3]],
    old_centers: &[[f32; 3]],
    counters: &[usize],
) -> f64 {
    let mut max_shift = 0.0_f64;
    for (slot, center) in centers.iter_mut().enumerate() {
        let scale = 1.0_f32 / counters[slot] as f32;
        for value in center.iter_mut() {
            *value *= scale;
        }
        if iter > 0 {
            let mut dist = 0.0_f64;
            for (value, old) in center.iter().zip(&old_centers[slot]) {
                let delta = f64::from(*value) - f64::from(*old);
                dist += delta * delta;
            }
            max_shift = max_shift.max(dist);
        }
    }
    max_shift
}

fn update_centers(
    data: &[[f32; 3]],
    iter: usize,
    labels: &mut [i32],
    centers: &mut [[f32; 3]],
    old_centers: &[[f32; 3]],
) -> f64 {
    centers.fill([0.0; 3]);
    let k = centers.len();
    let mut counters = vec![0_usize; k];
    accumulate_centers(data, labels, centers, &mut counters);
    fill_empty_clusters(data, k, labels, centers, &mut counters);
    normalize_centers(iter, centers, old_centers, &counters)
}

fn nearest_slot(sample: &[f32; 3], centers: &[[f32; 3]]) -> usize {
    let mut best_slot = 0;
    let mut min_dist = f64::MAX;
    for (slot, center) in centers.iter().enumerate() {
        let dist = f64::from(distance(sample, center));
        if min_dist > dist {
            min_dist = dist;
            best_slot = slot;
        }
    }
    best_slot
}

fn assign_labels(data: &[[f32; 3]], centers: &[[f32; 3]], labels: &mut [i32]) {
    for (index, sample) in data.iter().enumerate() {
        labels[index] = nearest_slot(sample, centers) as i32;
    }
}

fn compactness(data: &[[f32; 3]], labels: &[i32], centers: &[[f32; 3]]) -> f64 {
    data.iter()
        .enumerate()
        .map(|(index, sample)| f64::from(distance(sample, &centers[labels[index] as usize])))
        .sum()
}

fn record_best(best: &mut KMeans, labels: &[i32], centers: &[[f32; 3]], score: f64) {
    if score < best.compactness {
        *best = KMeans {
            labels: labels.to_vec(),
            centers: centers.to_vec(),
            compactness: score,
        };
    }
}

pub(super) fn kmeans(data: &[[f32; 3]], k: usize, rng: &mut Rng) -> KMeans {
    let n = data.len();
    let mut attempts = 3;
    let mut max_count = 100;
    let epsilon = 0.5_f64 * 0.5;
    if k == 1 {
        attempts = 1;
        max_count = 2;
    }
    let mut best = KMeans {
        labels: vec![0; n],
        centers: vec![[0.0; 3]; k],
        compactness: f64::MAX,
    };
    for _attempt in 0..attempts {
        let mut centers = vec![[0.0_f32; 3]; k];
        let mut old_centers = vec![[0.0_f32; 3]; k];
        let mut labels = vec![0_i32; n];
        let mut iter = 0_usize;
        loop {
            let mut max_shift = if iter == 0 { f64::MAX } else { 0.0 };
            std::mem::swap(&mut centers, &mut old_centers);
            if iter == 0 {
                centers = random_centers(data, k, rng);
            } else {
                max_shift = update_centers(data, iter, &mut labels, &mut centers, &old_centers);
            }
            iter += 1;
            let last = iter == max_count.max(2) || max_shift <= epsilon;
            if last {
                let score = compactness(data, &labels, &centers);
                record_best(&mut best, &labels, &centers, score);
                break;
            }
            assign_labels(data, &centers, &mut labels);
        }
    }
    best
}
