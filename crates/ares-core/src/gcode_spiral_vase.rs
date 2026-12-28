mod geometry;
mod project;

use geometry::{distance_f32, nearest_point_on_polyline};

pub(crate) use project::{
    ProjectSpiralVaseConfig, ProjectSpiralVaseLayer, ProjectSpiralVaseRunState,
};
