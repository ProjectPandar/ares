//! Measure tool core port of `libslic3r/Measure.cpp` / `Measure.hpp` and
//! `MeasureUtils.hpp` (OrcaSlicer 2.5.0).

mod angles;
mod assembly;
mod circle;
mod circle_distance;
mod distance;
mod features;
mod ops;
mod planes;
mod polynomial;
pub(crate) mod topology;
pub mod types;

pub use assembly::get_assembly_action;
pub use distance::{can_set_xyz_distance, get_measurement};
pub use ops::{Quaternion, Vec2, get_orthogonal};
pub use planes::Measuring;
pub use types::{
    AngleAndEdges, AssemblyAction, DistAndPoints, MeasurementResult, SurfaceFeature,
    SurfaceFeatureType, Vec3,
};
