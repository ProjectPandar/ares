use super::mesh::{Facet, Mesh};
use super::normal_key::NormalKey;
use crate::geometry::GccHashMap;
use crate::geometry::{
    fixed_gcc_sort_by,
    mesh_normals::{dot, sub},
};

/// `Orient.cpp:281-344`: unordered-map groups sorted with GCC `std::sort`.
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

#[derive(Clone, Copy, Default)]
struct AreaGroup {
    max_area: f32,
    total_area: f32,
    normal: [f32; 3],
}

fn add_groups(directions: &mut Vec<[f32; 3]>, facets: &[Facet], count: usize) {
    let mut alignments: GccHashMap<NormalKey, AreaGroup> = GccHashMap::default();
    for facet in facets {
        alignments.insert(NormalKey::quantized(facet.normal), AreaGroup::default());
    }
    for facet in facets {
        let key = NormalKey::quantized(facet.normal);
        let group = alignments.get_mut(&key).expect("alignment key inserted");
        group.total_area += facet.area;
        if facet.area > group.max_area {
            group.max_area = facet.area;
            group.normal = facet.normal;
        }
    }
    let mut align_counts: Vec<(NormalKey, AreaGroup)> = alignments
        .iter()
        .map(|(key, group)| (*key, *group))
        .collect();
    fixed_gcc_sort_by(&mut align_counts, |left, right| {
        left.1.total_area > right.1.total_area
    });
    directions.extend(
        align_counts
            .into_iter()
            .take(count)
            .map(|(_, group)| group.normal),
    );
}
