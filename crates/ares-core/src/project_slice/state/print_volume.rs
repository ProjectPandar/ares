//! `BuildVolume` print-volume gate (`BuildVolume.cpp:12-65,377-430`,
//! `BuildVolume.hpp:15-30,91-106`; `Model.cpp:692-702,2370-2379,3423-3469`).

mod all_paths;
mod bounds;
mod extruders;
mod height;
mod instances;
mod object_state;

pub(super) use instances::check_instances;

pub(crate) use crate::bed_shape::classify::{
    BedShape, Circle, SCENE_EPSILON, classify as classify_bed, extents,
};
use crate::{Project, SliceError};

/// `BuildVolume.hpp:91-99`: object-level containment classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObjectState {
    Inside,
    Colliding,
    Outside,
    Below,
    Limited,
}

/// A classified print volume ready for containment tests.
pub(crate) struct PrintVolume {
    shape: BedShape,
    max_z: f64,
    bed_min: [f64; 2],
    bed_max: [f64; 2],
    open_edge: Option<crate::project_slice::bed_open_edge::BedOpenEdge>,
    extruders: Vec<extruders::ExtruderVolume>,
}

impl PrintVolume {
    /// `BuildVolume.cpp:28-92`: classifies the bed polygon. Rectangle requires
    /// at least 4 vertices whose scaled signed area matches the bounding box;
    /// Circle fits a center/radius (`:52-63`, vertex tolerance 0.005, midpoint
    /// undercut 3 mm); remaining polygons with at least 3 vertices classify as
    /// `Convex` or `Custom` by `m_convex_hull.area() - m_area < sqr(SCALED_EPSILON)`.
    pub(crate) fn new(project: &Project) -> Result<Self, SliceError> {
        let edge = crate::project_slice::bed_open_edge::infinite_axis_edge(
            &project.settings().printer.remaining,
        );
        Self::at_with_edge(project, project.plate_origin(), edge)
    }

    /// `BuildVolume::type()`.
    pub(crate) fn shape(&self) -> &BedShape {
        &self.shape
    }

    pub(crate) fn extruder_count(&self) -> usize {
        self.extruders.len()
    }

    /// The print volume of the plate at `origin`.
    pub(crate) fn at(project: &Project, origin: (f64, f64)) -> Result<Self, SliceError> {
        Self::at_with_edge(project, origin, None)
    }

    pub(crate) fn at_with_edge(
        project: &Project,
        origin: (f64, f64),
        open_edge: Option<crate::project_slice::bed_open_edge::BedOpenEdge>,
    ) -> Result<Self, SliceError> {
        Self::from_settings(project.settings(), origin, open_edge)
    }

    pub(crate) fn from_settings(
        settings: &crate::ProjectSettings,
        origin: (f64, f64),
        open_edge: Option<crate::project_slice::bed_open_edge::BedOpenEdge>,
    ) -> Result<Self, SliceError> {
        let printer = &settings.printer.remaining;
        let area = &printer.printable_area.0;
        let max_z = height::scene_limit(printer.printable_height.0);
        // The bed shape is translated to the plate's grid position before
        // the gate (`PartPlate.cpp:3179-3187` `set_shape` adds the position
        // to every point) so the still-global instance coordinates are
        // tested against the equally-global shape.
        let translated = area
            .iter()
            .map(|point| crate::Point2d {
                x: point.x + origin.0,
                y: point.y + origin.1,
            })
            .collect::<Vec<_>>();
        let area = &translated;
        let (bed_min, bed_max) = extents(area);
        let shape = classify_bed(area);
        let extruders = extruders::extruder_volumes(settings, origin, area, &shape);
        Ok(Self {
            shape,
            max_z,
            bed_min,
            bed_max,
            open_edge,
            extruders,
        })
    }
}

mod state;
pub(crate) use state::instance_partly_outside;
pub(super) use state::{check_volume_gate, check_volume_gate_with_settings};
