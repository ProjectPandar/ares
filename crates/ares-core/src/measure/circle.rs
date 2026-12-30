use super::ops::{Quaternion, Vec2};
use super::types::{EPSILON, Vec3};

pub struct Mt19937 {
    state: [u32; 624],
    index: usize,
}

impl Mt19937 {
    pub fn new() -> Self {
        let mut state = [0_u32; 624];
        state[0] = 5489;
        for i in 1..624 {
            state[i] = 1812433253_u32
                .wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        Self { state, index: 624 }
    }
    fn twist(&mut self) {
        for i in 0..624 {
            let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % 624] & 0x7fff_ffff);
            let mag = if y & 1 != 0 { 0x9908_b0df } else { 0 };
            self.state[i] = self.state[(i + 397) % 624] ^ (y >> 1) ^ mag;
        }
        self.index = 0;
    }
    pub fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            self.twist();
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }
}

/// libstdc++ `uniform_int_distribution<unsigned>` downscaling (`_S_nd`)
/// for a 32-bit generator (`urngrange == UINT32_MAX`).
fn uniform_int(rng: &mut Mt19937, range: u32) -> u32 {
    let count = range + 1;
    loop {
        let g = rng.next_u32();
        let product = (g as u64) * (count as u64);
        let low = product as u32;
        if low < count {
            let threshold = count.wrapping_neg() % count;
            if low < threshold {
                continue;
            }
        }
        return (product >> 32) as u32;
    }
}

fn two_uniform(rng: &mut Mt19937, b0: u32, b1: u32) -> (u32, u32) {
    let x = uniform_int(rng, b0 * b1 - 1);
    (x / b1, x % b1)
}

/// libstdc++ `std::sample` selection sampling for forward iterators
/// (`__gen_two_uniform_ints` fast path, used for all borders < 65536 points).
fn sample_three(rng: &mut Mt19937, population: usize) -> [usize; 3] {
    let mut out = [0_usize; 3];
    let mut out_len = 0_usize;
    let mut first = 0_usize;
    let mut n = 3_usize;
    let mut unsampled = population;
    while n != 0 && unsampled >= 2 {
        let (p0, p1) = two_uniform(rng, unsampled as u32, (unsampled - 1) as u32);
        unsampled -= 1;
        if (p0 as usize) < n {
            out[out_len] = first;
            out_len += 1;
            n -= 1;
        }
        first += 1;
        if n == 0 {
            break;
        }
        unsampled -= 1;
        if (p1 as usize) < n {
            out[out_len] = first;
            out_len += 1;
            n -= 1;
        }
        first += 1;
    }
    while n != 0 {
        unsampled -= 1;
        if (uniform_int(rng, unsampled as u32) as usize) < n {
            out[out_len] = first;
            out_len += 1;
            n -= 1;
        }
        first += 1;
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct Circled {
    pub center: Vec2,
    pub radius: f64,
}

impl Circled {
    pub const INVALID: Self = Self {
        center: Vec2([0.0, 0.0]),
        radius: -1.0,
    };
}

pub fn circle_center(a: Vec2, bsrc: Vec2, csrc: Vec2, epsilon: f64) -> Vec2 {
    let b = bsrc.minus(a);
    let c = csrc.minus(a);
    let lb = b.squared_norm();
    let lc = c.squared_norm();
    let d = b.0[0] * c.0[1] - b.0[1] * c.0[0];
    if d.abs() < epsilon {
        let lbc = csrc.minus(bsrc).squared_norm();
        let sum = if lb > lc && lb > lbc {
            a.plus(bsrc)
        } else if lc > lb && lc > lbc {
            a.plus(csrc)
        } else {
            bsrc.plus(csrc)
        };
        return sum.scale(0.5);
    }
    let v = Vec2::new(lc * b.0[0] - lb * c.0[0], lc * b.0[1] - lb * c.0[1]);
    a.plus(Vec2::new(-v.0[1], v.0[0]).div_by(2.0 * d))
}

pub fn circle_ransac(input: &[Vec2], iterations: usize) -> (Circled, f64) {
    if input.len() < 3 {
        return (Circled::INVALID, f64::MAX);
    }
    let mut rng = Mt19937::new();
    let mut circle_best = Circled::INVALID;
    let mut err_min = f64::MAX;
    for _ in 0..iterations {
        let idx = sample_three(&mut rng, input.len());
        let samples = [input[idx[0]], input[idx[1]], input[idx[2]]];
        let mut c = Circled {
            center: circle_center(samples[0], samples[1], samples[2], EPSILON),
            radius: 0.0,
        };
        let mut radius = 0.0;
        for pt in input {
            radius += pt.minus(c.center).norm();
        }
        c.radius = radius / input.len() as f64;
        let mut err = 0.0_f64;
        for pt in input {
            err = err.max((pt.minus(c.center).norm() - c.radius).abs());
        }
        if err < err_min {
            err_min = err;
            circle_best = c;
        }
    }
    (circle_best, err_min)
}

/// Measure.cpp `get_center_and_radius`: rotate border into the XY plane,
/// fit the circle, rotate the center back (z from the last projected point).
pub fn get_center_and_radius(points: &[Vec3], q: Quaternion) -> (Vec3, f64, f64) {
    let mut out = Vec::with_capacity(points.len());
    let mut z = 0.0;
    let trafo = q.to_rotation_matrix();
    for &pt in points {
        let transformed = super::ops::mat3_vec(trafo, pt);
        z = transformed.z();
        out.push(Vec2::new(transformed.x(), transformed.y()));
    }
    let iterations = if points.len() < 10 {
        2
    } else if points.len() < 100 {
        4
    } else {
        6
    };
    let (circle, error) = circle_ransac(&out, iterations);
    let center = super::ops::mat3_vec(
        super::ops::inverse3(trafo),
        Vec3::new(circle.center.0[0], circle.center.0[1], z),
    );
    (center, circle.radius, error)
}
