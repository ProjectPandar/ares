use crate::{
    geometry::ExPolygon,
    project_slice::{
        perimeters::classic::{
            entity_collections::ExtrusionEntityCollection, gap_extrusion::GapFillEntity,
            traversal::PreparedPostClassicTraversal,
        },
        region_slices::RegionSurface,
    },
};

/// Post-perimeter result crossing the layer-region boundary. A classic build
/// has a prepared traversal and materialized perimeter records; a loaded
/// cache plate carries the cache state directly so the emit path consumes it
/// without ever fabricating a classic predecessor.
pub(in crate::project_slice) enum PreparedPostPerimeters {
    Classic(PreparedPostLayerRegionPerimeters),
    Loaded(Box<crate::project_slice::slicedata::load::LoadedPlateState>),
}

impl PreparedPostPerimeters {
    pub(in crate::project_slice) fn loaded(
        state: crate::project_slice::slicedata::load::LoadedPlateState,
    ) -> Self {
        Self::Loaded(Box::new(state))
    }
}

pub(in crate::project_slice) struct PreparedPostLayerRegionPerimeters {
    pub(in crate::project_slice) predecessor: Box<PreparedPostClassicTraversal>,
    pub(in crate::project_slice) objects: Vec<PreparedLayerRegionPerimeterObject>,
}

pub(in crate::project_slice) struct PreparedLayerRegionPerimeterObject {
    pub(in crate::project_slice) records: Vec<Option<PreparedLayerRegionPerimeterRecord>>,
}

pub(in crate::project_slice) struct PreparedLayerRegionPerimeterRecord {
    pub(in crate::project_slice) perimeters: Vec<ExtrusionEntityCollection>,
    pub(in crate::project_slice) thin_fills: Vec<GapFillEntity>,
    pub(in crate::project_slice) fill_surfaces: Vec<RegionSurface>,
    pub(in crate::project_slice) fill_expolygons: Vec<ExPolygon>,
    pub(in crate::project_slice) fill_no_overlap_expolygons: Vec<ExPolygon>,
}
