//! `orientation::AutoOrienter` (`Orient.cpp:78-572`). The input mesh is borrowed;
//! selecting a rotation is separate from applying it to a project or instance.
mod candidates;
mod cooling;
mod for_cooling;
mod mesh;
mod project;
pub(crate) use project::apply_cli_orientation;
pub use project::{auto_orient_instance, auto_orient_object};
mod score;
mod types;
use super::eigen::{euler_angles_210, rotation_from_two_vectors};
use crate::geometry::mesh_normals::dot;
use crate::geometry::{GccHashKey, GccHashMap, fixed_gcc_sort_by};
use crate::{ProjectMesh, SliceError};
pub(crate) use for_cooling::orient_for_cooling;
pub use types::{
    CoolingOrientation, OrientMesh, OrientParams, Orientation, OrientationCost,
    OrientationDiagnostic, OrientationReport,
};

/// Raw `TriangleMesh*` constructor: source defaults, including ASCENT=-0.5.
pub fn auto_orient_mesh(mesh: &ProjectMesh) -> Result<Orientation, SliceError> {
    process(mesh, &OrientParams::default(), None)
}

/// `_orient` class inputs in request order. Scheduling independent requests may
/// run externally; each request always calculates the same optional outputs.
pub fn auto_orient(
    meshes: &[OrientMesh<'_>],
    params: &OrientParams,
) -> Result<Vec<Orientation>, SliceError> {
    meshes
        .iter()
        .map(|item| {
            let mut params = *params;
            params.ascent = (std::f64::consts::PI
                - item.overhang_angle * std::f64::consts::PI / 180.)
                .cos() as f32;
            process(item.mesh, &params, item.cooling_direction)
        })
        .collect()
}

#[derive(Clone, Copy, Default, PartialEq)]
struct DirectionKey([f32; 3]);

impl GccHashKey for DirectionKey {
    fn gcc_hash(&self) -> u64 {
        let hash = |value: f32| ((value * 100.0 + 100.0) as i32) as i64 as u64;
        hash(self.0[0])
            .wrapping_add(hash(self.0[1]).wrapping_mul(101))
            .wrapping_add(hash(self.0[2]).wrapping_mul(10221))
    }
}

fn process(
    input: &ProjectMesh,
    params: &OrientParams,
    machine: Option<[f64; 3]>,
) -> Result<Orientation, SliceError> {
    let mesh = mesh::Mesh::new(input)?;
    let evaluated: Vec<_> = candidates::directions(&mesh)
        .into_iter()
        .map(|direction| score::evaluate(&mesh, direction, params, machine.is_some()))
        .collect();
    // `Orient.cpp:154-175`: print rows in evaluation order, then store results
    // in `std::unordered_map<Vec3f, CostItems, VecHash>` and copy its iteration
    // order into `results_vector` before the libstdc++ `std::sort`.
    let mut result_map: GccHashMap<DirectionKey, usize> = GccHashMap::default();
    for (index, item) in evaluated.iter().enumerate() {
        result_map.insert(DirectionKey(item.direction), index);
    }
    let mut results: Vec<usize> = result_map.iter().map(|(_, &index)| index).collect();
    fixed_gcc_sort_by(&mut results, |&a, &b| {
        evaluated[a].score < evaluated[b].score
    });
    let mut best = 0;
    let mut best_direction = evaluated[results[0]].direction;
    for i in 1..results.len() - 1 {
        let item = &evaluated[results[i]];
        let top = &evaluated[results[0]];
        if f64::from((item.score - top.score).abs()) < 1e-4
            && f64::from((dot(top.direction, [0., 0., 1.]) - 1.).abs()) > 1e-4
        {
            if f64::from((dot(item.direction, [0., 0., 1.]) - 1.).abs()) < 1e-8 {
                best = i;
                best_direction = [0., 0., 1.];
                break;
            }
        } else {
            break;
        }
    }
    let mut best_cost = evaluated[results[0]].costs.clone();
    best_cost.direction = best_direction;
    let tested = evaluated.iter().map(|item| item.costs.clone()).collect();
    let report = OrientationReport {
        tested,
        best: best_cost,
    };
    let selected = &evaluated[results[best]];
    let direction = best_direction.map(f64::from);
    let (axis, angle, rotation_matrix) = rotation_from_two_vectors(direction, [0., 0., 1.]);
    let angles = euler_angles_210(rotation_matrix);
    let euler_angles = [angles[2], angles[1], angles[0]];
    let cooling = machine.map(|machine| {
        let direction = cooling::direction(&mesh, euler_angles, &selected.cooling, machine);
        let (axis, angle, rotation_matrix) = rotation_from_two_vectors(direction, machine);
        CoolingOrientation {
            direction,
            axis,
            angle,
            rotation_matrix,
        }
    });
    Ok(Orientation {
        direction,
        axis,
        angle,
        rotation_matrix,
        euler_angles,
        cooling,
        report,
    })
}
