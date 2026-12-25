use super::mesh::{Facet, Mesh};
use crate::geometry::mesh_normals::{dot, sub};
use crate::geometry::{GccHashKey, GccHashMap, fixed_gcc_sort_by};

/// `Orient.cpp:281-344`; libstdc++ unordered_map iteration and sort order.
pub(super) fn directions(mesh: &Mesh) -> Vec<[f32; 3]> {
    let mut directions = vec![[0., 0., -1.]];
    add_groups(&mut directions, &mesh.facets, 10);
    add_groups(&mut directions, &mesh.hull, 14);
    const Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
    directions.extend([
        [0., 0., -1.],
        [Q, 0., -Q],
        [0., Q, -Q],
        [-Q, 0., -Q],
        [0., -Q, -Q],
        [1., 0., 0.],
        [Q, Q, 0.],
        [0., 1., 0.],
        [-Q, Q, 0.],
        [-1., 0., 0.],
        [-Q, -Q, 0.],
        [0., -1., 0.],
        [Q, -Q, 0.],
        [Q, 0., Q],
        [0., Q, Q],
        [-Q, 0., Q],
        [0., -Q, Q],
        [0., 0., 1.],
    ]);
    let mut unique = Vec::with_capacity(directions.len());
    for direction in directions {
        if dot(direction, direction) == 0.
            || unique.iter().any(|&prior| {
                let delta = sub(prior, direction);
                dot(delta, delta)
                    <= 1e-7_f32.powi(2) * dot(prior, prior).min(dot(direction, direction))
            })
        {
            continue;
        }
        unique.push(direction);
    }
    unique
        .into_iter()
        .map(|direction| direction.map(|v| -v))
        .collect()
}

/// Quantized normal key (`quantize_vec3f`, `Orient.cpp:131-136`): the quantized
/// floats are equal exactly when the integer floor values are equal.
#[derive(Clone, Copy, Default, PartialEq)]
struct NormalKey([i32; 3]);

impl GccHashKey for NormalKey {
    fn gcc_hash(&self) -> u64 {
        let hash = |key: i32| {
            let quantized = key as f32 / 1000.0;
            (quantized * 100.0 + 100.0) as i32 as i64 as u64
        };
        hash(self.0[0])
            .wrapping_add(hash(self.0[1]).wrapping_mul(101))
            .wrapping_add(hash(self.0[2]).wrapping_mul(10221))
    }
}

#[derive(Clone, Copy, Default)]
struct Group {
    max_area: f32,
    total_area: f32,
    normal: [f32; 3],
}

fn add_groups(directions: &mut Vec<[f32; 3]>, facets: &[Facet], count: usize) {
    let mut alignments: GccHashMap<NormalKey, Group> = GccHashMap::default();
    let quantized = |normal: [f32; 3]| NormalKey(normal.map(|v| (v * 1000.).floor() as i32));
    // `Orient.cpp:287-289`: insertion loop first, then accumulation
    // (`:292-297`) in facet order.
    for facet in facets {
        let key = quantized(facet.normal);
        if alignments.get(&key).is_none() {
            alignments.insert(key, Group::default());
        }
    }
    for facet in facets {
        let key = quantized(facet.normal);
        let group = alignments.get_mut(&key).unwrap();
        group.total_area += facet.area;
        if facet.area > group.max_area {
            group.normal = facet.normal;
            group.max_area = facet.area;
        }
    }
    let mut align_counts: Vec<_> = alignments
        .iter()
        .map(|(&key, &group)| (key, group))
        .collect();
    fixed_gcc_sort_by(&mut align_counts, |a, b| a.1.total_area > b.1.total_area);
    directions.extend(
        align_counts
            .into_iter()
            .take(count)
            .map(|(_, group)| group.normal),
    );
}
