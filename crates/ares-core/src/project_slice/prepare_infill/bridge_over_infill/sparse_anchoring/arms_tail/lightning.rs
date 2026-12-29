use crate::fill::lightning::generator::Generator;
use crate::project_slice::{fill_entities::lightning::surface_lines, group_fills::SurfaceFill};
use crate::{
    SliceError,
    geometry::{CoordinateScale, Polyline},
};

/// The anchors are the lines that will be printed (`Fill.cpp`,
/// `Layer::generate_sparse_infill_polylines_for_anchoring`).
pub(super) fn append(
    fill: &SurfaceFill,
    generator: &Generator,
    layer_index: usize,
    scale: CoordinateScale,
    result: &mut Vec<Polyline>,
) -> Result<(), SliceError> {
    for surface in &fill.expolygons {
        result.extend(surface_lines(
            surface,
            &fill.params,
            generator,
            layer_index,
            scale,
        )?);
    }
    Ok(())
}
