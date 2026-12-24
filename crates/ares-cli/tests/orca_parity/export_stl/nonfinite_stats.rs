use super::nonfinite_support::{
    Facet, ascii_stl, binary_stl, compare_export, nan_facet, with_extra, with_first,
};

#[test]
fn nonfinite_nan_facet_excluded_from_read_statistics() {
    let nan = nan_facet();
    let base = gap_box_facets();
    for (position, facets) in [
        ("nan-first", with_first(base.clone(), nan)),
        ("nan-last", with_extra(base, nan)),
    ] {
        for (format, input) in [
            ("binary", binary_stl(&facets)),
            ("ascii", ascii_stl(&facets)),
        ] {
            compare_export(&format!("{position}-{format}"), &input);
        }
    }
}

#[test]
fn nonfinite_zero_facet_still_counts_in_read_statistics() {
    let zero = [[0.0; 3]; 3];
    let base = gap_box_facets();
    for (position, facets) in [
        ("zero-first", with_first(base.clone(), zero)),
        ("zero-last", with_extra(base, zero)),
    ] {
        compare_export(position, &binary_stl(&facets));
    }
}

fn gap_box_facets() -> Vec<Facet> {
    let vertices = [
        [0, 0, 0],
        [1, 0, 0],
        [1, 1, 0],
        [0, 1, 0],
        [0, 0, 1],
        [1, 0, 1],
        [1, 1, 1],
        [0, 1, 1],
    ]
    .map(|bits| {
        [
            bits[0] as f32 * 20.0 + 110.0,
            bits[1] as f32 * 20.0 + 110.0,
            bits[2] as f32 * 20.0 + 110.0,
        ]
    });
    const FACES: [[usize; 3]; 12] = [
        [0, 2, 3],
        [0, 3, 1],
        [4, 5, 7],
        [4, 7, 6],
        [0, 1, 5],
        [0, 5, 4],
        [2, 6, 7],
        [2, 7, 3],
        [0, 4, 6],
        [0, 6, 2],
        [1, 3, 7],
        [1, 7, 5],
    ];
    FACES
        .iter()
        .enumerate()
        .map(|(index, face)| {
            face.map(|slot| {
                let mut point = vertices[slot];
                if matches!(index, 2 | 3) {
                    point[2] += 10.5;
                }
                point
            })
        })
        .collect()
}
