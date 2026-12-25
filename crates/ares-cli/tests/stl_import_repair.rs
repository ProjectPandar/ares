use std::{fs, path::PathBuf};

use ares_core::load_model;

#[test]
fn repeated_corner_only_mesh_fails_to_load() {
    // Every facet collapsed to a repeated corner: removal leaves no remainder.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/cube10.stl");
    let mut input = fs::read(path).unwrap();
    let count = u32::from_le_bytes(input[80..84].try_into().unwrap()) as usize;
    for facet in 0..count {
        let base = 84 + facet * 50;
        let second = input[base + 24..base + 36].to_vec();
        input[base + 36..base + 48].copy_from_slice(&second);
    }
    let error = load_model(&input).unwrap_err();
    assert!(error.to_string().contains("degenerate"), "{error}");
}
