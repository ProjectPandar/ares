//! Prepare-view center-of-mass markers (`GLCanvas3D.cpp:1014-1020, 1041-1158`,
//! `ConnectedBodies.cpp:161-340`, `TriangleMesh.cpp:1508-1535`).

mod connected_bodies;
mod island;
mod markers;
mod mass_properties;
mod solid_bodies;

pub(crate) use connected_bodies::connected_bodies;
pub(crate) use island::IslandLocator;
pub use markers::{CenterOfMass, CenterOfMassCache, CenterOfMassMarker, CenterOfMassMarkers};
pub use mass_properties::{MassProperties, its_mass_properties};
pub use solid_bodies::{MeshInPlace, SolidBody, solid_bodies};
