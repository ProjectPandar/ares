use crate::geometry::Polygon;

/// `BedExcludeRegion::Purpose`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Purpose {
    #[default]
    MaterialKeepout,
    CollisionVolume,
}

/// `BedExcludeRegion` (`PrintConfig.hpp:2545-2558`): a bed polygon kept clear between `z_min` and
/// `z_max` mm.
#[derive(Clone, Debug, PartialEq)]
pub struct BedExcludeRegion {
    pub polygon: Polygon,
    pub z_min: f64,
    pub z_max: f64,
    pub purpose: Purpose,
    pub has_z_range: bool,
}

impl BedExcludeRegion {
    pub fn is_collision_volume(&self) -> bool {
        self.purpose == Purpose::CollisionVolume
    }
}
