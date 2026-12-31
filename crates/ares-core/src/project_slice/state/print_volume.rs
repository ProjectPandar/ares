//! `BuildVolume` print-volume gate (`BuildVolume.cpp:12-65,377-430`,
//! `BuildVolume.hpp:15-30,91-106`; `Model.cpp:692-702,2370-2379,3423-3469`).

mod all_paths;
mod bounds;
mod circle;
mod convex;
mod extruders;
mod height;
mod instances;

pub(super) use instances::check_instances;

use crate::{Project, SliceError};
use bounds::extents;
use circle::fit_circle;
use convex::{convex_hull, is_convex_polygon, is_scaled_rectangle};

/// `BuildVolume.hpp:106`: the plater-level epsilon.
const SCENE_EPSILON: f64 = 1e-4;

/// `BuildVolume.hpp:91-99`: object-level containment classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObjectState {
    Inside,
    Colliding,
    Outside,
    Below,
    Limited,
}

/// RANSAC-fitted circle in fixed coordinates (`BuildVolume.cpp:38-63`).
pub(crate) struct Circle {
    pub(crate) center: [f64; 2],
    pub(crate) radius: f64,
}

/// `BuildVolume.cpp:15-21`: the bed's classified shape. `Rectangle` uses
/// `volume_state_bbox`; `Circle`, `Convex`, and `Custom` test per transformed
/// mesh vertex (`BuildVolume.cpp:384-422 object_state`); `Invalid` (fewer than
/// three points) keeps the bed extents for the bounding-box overlap precheck.
pub(crate) enum BedShape {
    Rectangle { min: [f64; 2], max: [f64; 2] },
    Circle(Circle),
    Convex { hull: Vec<[f64; 2]> },
    Custom { hull: Vec<[f64; 2]> },
    Invalid,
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
        let shape = if is_scaled_rectangle(area) {
            BedShape::Rectangle {
                min: bed_min,
                max: bed_max,
            }
        } else if area.len() < 3 {
            BedShape::Invalid
        } else if let Some(circle) = fit_circle(area) {
            BedShape::Circle(circle)
        } else {
            let hull = convex_hull(area);
            if is_convex_polygon(area, &hull) {
                BedShape::Convex { hull }
            } else {
                BedShape::Custom { hull }
            }
        };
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

/// `print_volume` data for the scene shader (`GLCanvas3D.cpp:9719-9745`):
/// rectangle 0, circle 1, other 2. Bounds are already in world/plate space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrintVolumeBed {
    Rectangle { min: [f64; 2], max: [f64; 2] },
    Circle { center: [f64; 2], radius: f64 },
    Other,
}

/// Bed classification and `GLVolumeCollection::check_outside_state`'s
/// `partly_inside` per object/instance/volume.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintVolumeShading {
    pub bed: PrintVolumeBed,
    pub max_z: f64,
    pub partly_inside: Vec<Vec<Vec<bool>>>,
    pub extruder_printable_heights: Option<[f64; 2]>,
}

impl PrintVolume {
    pub fn shading(&self, project: &Project) -> PrintVolumeShading {
        let bed = match &self.shape {
            BedShape::Rectangle { min, max } => PrintVolumeBed::Rectangle {
                min: [min[0] - SCENE_EPSILON, min[1] - SCENE_EPSILON],
                max: [max[0] + SCENE_EPSILON, max[1] + SCENE_EPSILON],
            },
            BedShape::Circle(circle) => {
                let scale = crate::geometry::CoordinateScale::Normal.factor();
                PrintVolumeBed::Circle {
                    center: [circle.center[0] * scale, circle.center[1] * scale],
                    radius: (circle.radius + SCENE_EPSILON) * scale,
                }
            }
            BedShape::Convex { .. } | BedShape::Custom { .. } | BedShape::Invalid => {
                PrintVolumeBed::Other
            }
        };
        let heights = &project
            .settings()
            .printer
            .remaining
            .extruder_printable_height
            .0;
        let extruder_printable_heights = (heights.len() > 1).then(|| {
            [0, 1].map(|index| match heights.get(index) {
                Some(crate::Nullable::Value(value)) => value.0,
                _ => 0.0,
            })
        });
        PrintVolumeShading {
            bed,
            max_z: self.max_z,
            extruder_printable_heights,
            partly_inside: project
                .objects()
                .iter()
                .map(|object| {
                    object
                        .instances()
                        .iter()
                        .map(|instance| self.instance_partly_inside(object, instance))
                        .collect()
                })
                .collect(),
        }
    }

    fn instance_partly_inside(
        &self,
        object: &crate::ProjectObject,
        instance: &crate::ProjectInstance,
    ) -> Vec<bool> {
        let matrix = instance.transform();
        let mut states = Vec::with_capacity(object.volumes().len());
        let mut flags = (false, false, false);
        for volume in object.volumes() {
            let Some(state) = self.volume_shading_state(volume, matrix) else {
                states.push(None);
                continue;
            };
            let below = state == ObjectState::Below;
            if !below {
                record_shading_state(state, &mut flags);
            }
            states.push(Some((below, state == ObjectState::Colliding)));
        }
        let instance_partly = flags.2 || (flags.0 && flags.1);
        states
            .into_iter()
            .map(|state| match state {
                Some((below, colliding)) => {
                    instance.printable() && !below && (colliding || instance_partly)
                }
                None => false,
            })
            .collect()
    }

    fn volume_shading_state(
        &self,
        volume: &crate::ProjectVolume,
        instance_matrix: crate::Transform3d,
    ) -> Option<ObjectState> {
        if volume.volume_type() != crate::ProjectVolumeType::ModelPart {
            return None;
        }
        Some(self.volume_state(volume, instance_matrix.then(volume.transform())))
    }
}

fn record_shading_state(state: ObjectState, flags: &mut (bool, bool, bool)) {
    match state {
        ObjectState::Colliding => {
            flags.0 = true;
            flags.1 = true;
            flags.2 = true;
        }
        ObjectState::Outside => flags.1 = true,
        ObjectState::Inside | ObjectState::Limited => flags.0 = true,
        ObjectState::Below => {}
    }
}

/// The current plate's bed kind and per-volume `partly_inside` flags.
pub fn print_volume_shading(project: &Project) -> Result<PrintVolumeShading, SliceError> {
    let volume = PrintVolume::new(project)?;
    Ok(volume.shading(project))
}

mod state;
pub(crate) use state::instance_partly_outside;
pub(super) use state::{check_volume_gate, check_volume_gate_with_settings};
