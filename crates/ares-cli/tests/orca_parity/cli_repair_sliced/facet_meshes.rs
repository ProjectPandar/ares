//! Painted-cube fixture builders for the facet-paint repair witnesses.

use std::path::{Path, PathBuf};

use super::meshes::splice_model;

const CUBE_VERTICES: [[f32; 3]; 8] = [
    [5.0, -5.0, -5.0],
    [-5.0, -5.0, -5.0],
    [5.0, 5.0, -5.0],
    [-5.0, 5.0, -5.0],
    [5.0, 5.0, 5.0],
    [-5.0, -5.0, 5.0],
    [5.0, -5.0, 5.0],
    [-5.0, 5.0, 5.0],
];

const CUBE_TRIANGLES: [[usize; 3]; 12] = [
    [0, 1, 2],
    [2, 1, 3],
    [4, 5, 6],
    [7, 5, 4],
    [5, 1, 6],
    [6, 1, 0],
    [2, 3, 4],
    [4, 3, 7],
    [3, 1, 7],
    [7, 1, 5],
    [6, 0, 4],
    [4, 0, 2],
];

pub(super) type PaintedTriangle<'a> = ([usize; 3], &'a [(&'a str, &'a str)]);

pub(super) fn stock_fuzzy_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/painted-fuzzy/stock-fuzzy-painted-face.3mf")
}

pub(super) fn cube_painted_triangles<'a>(
    painted: &[(usize, &'a [(&'a str, &'a str)])],
) -> Vec<PaintedTriangle<'a>> {
    CUBE_TRIANGLES
        .iter()
        .enumerate()
        .map(|(index, triangle)| {
            let attrs = painted
                .iter()
                .find(|(painted_index, _)| *painted_index == index)
                .map_or(&[][..], |(_, attrs)| attrs);
            (*triangle, attrs)
        })
        .collect()
}

pub(super) fn painted_fixture(base: &Path, triangles: &[PaintedTriangle<'_>]) -> Vec<u8> {
    let triangles = triangles
        .iter()
        .map(|([a, b, c], attrs)| {
            let attrs = attrs
                .iter()
                .map(|(name, value)| format!(" {name}=\"{value}\""))
                .collect::<String>();
            format!("     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{attrs}/>\n")
        })
        .collect::<String>();
    splice_model(base, &CUBE_VERTICES, &triangles)
}
