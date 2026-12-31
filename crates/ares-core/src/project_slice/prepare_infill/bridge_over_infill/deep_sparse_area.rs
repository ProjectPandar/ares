use crate::{
    geometry::{
        ClipperError, CoordinateScale, ExPolygon, JoinType, Polygon, closing_ex,
        difference_polygons_paths, union_expolygons,
    },
    project_slice::{
        layers::PlannedLayer,
        region_slices::{RegionSurface, RegionSurfaceKind},
    },
};

const TARGET_FLOW_HEIGHT_FACTOR: f32 = 0.9;
const EPSILON: f64 = 1.0e-4;
const MITER_LIMIT: f64 = 3.0;

pub(in crate::project_slice) struct DeepSparseLayer<'a> {
    pub(in crate::project_slice) planned: &'a PlannedLayer,
    pub(in crate::project_slice) regions: Vec<DeepSparseRegion<'a>>,
}

pub(in crate::project_slice) struct DeepSparseRegion<'a> {
    pub(in crate::project_slice) fill_surfaces: &'a [RegionSurface],
    pub(in crate::project_slice) sparse_infill_density_percent: f64,
}

pub(in crate::project_slice) fn gather_deep_sparse_infill_area(
    layers: &[DeepSparseLayer<'_>],
    candidate_layer_index: usize,
    target_flow_height: f32,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, ClipperError> {
    debug_assert!(candidate_layer_index > 0);
    debug_assert!(candidate_layer_index < layers.len());
    debug_assert!(target_flow_height.is_finite() && target_flow_height > 0.0);

    let bottom_z = layers[candidate_layer_index].planned.print_z
        - f64::from(target_flow_height * TARGET_FLOW_HEIGHT_FACTOR)
        - EPSILON;
    let mut sparse = Vec::new();
    let mut non_sparse = Vec::new();
    for layer_index in (0..candidate_layer_index).rev() {
        let layer = &layers[layer_index];
        if layer.planned.print_z < bottom_z && layer_index < candidate_layer_index - 1 {
            break;
        }
        for (surface, density) in layer.regions.iter().flat_map(|region| {
            region
                .fill_surfaces
                .iter()
                .map(move |surface| (surface, region.sparse_infill_density_percent))
        }) {
            let (kind, expolygon, ..) = surface.as_parts();
            if (kind == RegionSurfaceKind::Internal && density < 100.0)
                || kind == RegionSurfaceKind::InternalVoid
            {
                sparse.push(expolygon.clone());
            } else {
                non_sparse.push(expolygon.clone());
            }
        }
    }

    if sparse.is_empty() {
        return Ok(Vec::new());
    }
    let scaled_epsilon = scale.scaled_delta(EPSILON) as f32;
    let build_sparse = || -> Result<Vec<ExPolygon>, ClipperError> {
        let s = union_expolygons(&sparse, &[])?;
        closing_ex(&s, scaled_epsilon, JoinType::Miter, MITER_LIMIT)
    };
    if non_sparse.is_empty() {
        let sparse = build_sparse()?;
        return Ok(flatten_expolygons(&sparse));
    }
    let build_non_sparse = || -> Result<Vec<ExPolygon>, ClipperError> {
        let ns = union_expolygons(&non_sparse, &[])?;
        closing_ex(&ns, scaled_epsilon, JoinType::Miter, MITER_LIMIT)
    };
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    let (sparse_res, non_sparse_res) = rayon::join(build_sparse, build_non_sparse);
    #[cfg(not(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    )))]
    let (sparse_res, non_sparse_res) = (build_sparse(), build_non_sparse());
    let sparse = sparse_res?;
    if sparse.is_empty() {
        return Ok(Vec::new());
    }
    let non_sparse = non_sparse_res?;
    difference_polygons_paths(
        &flatten_expolygons(&sparse),
        &flatten_expolygons(&non_sparse),
    )
}

fn flatten_expolygons(expolygons: &[ExPolygon]) -> Vec<Polygon> {
    expolygons
        .iter()
        .flat_map(|expolygon| {
            std::iter::once(expolygon.contour().clone()).chain(expolygon.holes().iter().cloned())
        })
        .collect()
}
