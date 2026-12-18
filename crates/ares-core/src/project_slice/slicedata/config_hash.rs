//! Native `PrintRegion::config_hash()` (`Print.cpp:120-130`) ported from the
//! upstream `PrintRegionConfig` declaration order.

use crate::{
    FloatOrPercent, Nullable,
    options::{OrcaBool, OrcaFloat, OrcaInt, Percent},
};

use super::config_hash_fields::{FIELDS, hash_field};

const M: u64 = 0xc6a4a7935bd1e995;
const R: u32 = 47;
const SEED: u64 = 0xc70f6907;
const HASH_MIX_M: u64 = 0x0e9846af9b1a615d;

pub(in crate::project_slice) fn region_config_hash(options: &crate::RegionOptions) -> u64 {
    FIELDS
        .iter()
        .fold(0_u64, |seed, key| combine(seed, hash_field(key, options)))
}

fn combine(seed: u64, value: u64) -> u64 {
    mix(seed.wrapping_add(0x9e3779b9).wrapping_add(value))
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 32;
    x = x.wrapping_mul(HASH_MIX_M);
    x ^= x >> 32;
    x = x.wrapping_mul(HASH_MIX_M);
    x ^ (x >> 28)
}

/// `std::_Hash_bytes` (`MurmurHash2` 64-bit, seed `0xc70f6907`).
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = SEED ^ (bytes.len() as u64).wrapping_mul(M);
    let (chunks, rem) = bytes.as_chunks::<8>();
    for chunk in chunks {
        let mut k = u64::from_le_bytes(*chunk);
        k = k.wrapping_mul(M);
        k ^= k >> R;
        k = k.wrapping_mul(M);
        h ^= k;
        h = h.wrapping_mul(M);
    }
    if !rem.is_empty() {
        for (index, byte) in rem.iter().enumerate() {
            h ^= u64::from(*byte) << (8 * index);
        }
        h = h.wrapping_mul(M);
    }
    h ^= h >> R;
    h = h.wrapping_mul(M);
    h ^ h >> R
}

pub(super) fn hash_str(value: &str) -> u64 {
    hash_bytes(value.as_bytes())
}

pub(super) fn hash_double(value: f64) -> u64 {
    if value == 0.0 {
        return 0;
    }
    let bits = if value.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        value.to_bits()
    };
    hash_bytes(&bits.to_le_bytes())
}

pub(super) fn fold_values(values: impl IntoIterator<Item = u64>) -> u64 {
    values.into_iter().fold(0_u64, combine)
}

pub(super) fn hash_ints(values: &[OrcaInt]) -> u64 {
    fold_values(values.iter().map(|value| value.0 as i64 as u64))
}

pub(super) fn hash_strings(values: &[String]) -> u64 {
    fold_values(values.iter().map(|value| hash_str(value)))
}

pub(super) fn hash_fp(value: FloatOrPercent) -> u64 {
    hash_fp_impl(value)
}

fn hash_fp_impl(value: FloatOrPercent) -> u64 {
    match value {
        FloatOrPercent::Float(value) => hash_double(value),
        FloatOrPercent::Percent(value) => hash_double(value.0) ^ 0x9e3779b9,
    }
}

pub(super) fn hash_percents_nullable(values: &[Nullable<Percent>]) -> u64 {
    fold_values(values.iter().map(|value| match value {
        Nullable::Nil => hash_double(f64::NAN),
        Nullable::Value(value) => hash_double(value.0),
    }))
}

pub(super) fn hash_floats_nullable(values: &[Nullable<OrcaFloat>]) -> u64 {
    fold_values(values.iter().map(|value| match value {
        Nullable::Nil => hash_double(f64::NAN),
        Nullable::Value(value) => hash_double(value.0),
    }))
}

pub(super) fn hash_bools_nullable(values: &[Nullable<OrcaBool>]) -> u64 {
    fold_values(values.iter().map(|value| match value {
        Nullable::Nil => 255,
        Nullable::Value(value) => u64::from(value.0),
    }))
}

pub(super) fn hash_fps_nullable(values: &[Nullable<FloatOrPercent>]) -> u64 {
    fold_values(values.iter().map(|value| match value {
        Nullable::Nil => hash_double(f64::NAN),
        Nullable::Value(value) => hash_fp(*value),
    }))
}

pub(super) fn hash_fuzzy_distance(value: f64) -> u64 {
    let default = f64::from(0.3_f32);
    if (value - default).abs() <= 1e-4 {
        hash_double(default)
    } else {
        hash_double(value)
    }
}
