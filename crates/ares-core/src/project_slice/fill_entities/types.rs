pub(super) type FillBounds<'a> = (
    crate::geometry::BoundingBox,
    crate::project_slice::prepare_infill::external_surfaces::LayerBodyBounds<'a>,
);

/// Per-call fill context for the shared surface-polylines entries.
/// `link_max_length` and `dont_adjust` are the caller-set `FillParams` bits
/// (`FillBase.hpp:60-61,190`): `SupportCommon.cpp:450-453,1886` fixes them
/// for support ironing (`dont_adjust` true, `link_max_length = 3 × spacing`),
/// while sparse fills leave the defaults (`group_fills` derives
/// `dont_adjust` from the bridge surface type).
#[derive(Clone, Copy)]
pub(in crate::project_slice) struct SurfaceCall {
    pub(in crate::project_slice) dont_alternate_fill_direction: bool,
    pub(in crate::project_slice) layer_id: usize,
    pub(in crate::project_slice) reference: crate::geometry::Point,
    pub(in crate::project_slice) scale: crate::geometry::CoordinateScale,
    pub(in crate::project_slice) link_max_length: f64,
    pub(in crate::project_slice) dont_adjust: bool,
}

use crate::{
    ExtrusionRole,
    project_slice::perimeters::classic::{
        entity_collections::ExtrusionEntityCollection, gap_extrusion::GapFillEntity,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct FillExtrusionPath {
    pub(in crate::project_slice) polyline:
        crate::project_slice::perimeters::classic::materialize::Polyline3,
    pub(in crate::project_slice) z_contoured: bool,
    pub(in crate::project_slice) role: ExtrusionRole,
    pub(in crate::project_slice) mm3_per_mm: f64,
    pub(in crate::project_slice) width: f32,
    pub(in crate::project_slice) height: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) enum FillExtrusionEntity {
    Path(FillExtrusionPath),
    /// `ExtrusionPathOriented` (`ExtrusionEntity.hpp:364-372`): never reversed.
    Oriented(FillExtrusionPath),
    VariableWidth(GapFillEntity),
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) struct FillExtrusionCollection {
    pub(in crate::project_slice) entities: Vec<FillExtrusionEntity>,
    pub(in crate::project_slice) no_sort: bool,
}

impl FillExtrusionCollection {
    pub(in crate::project_slice) fn is_ironing(&self) -> bool {
        !self.entities.is_empty()
            && self.entities.iter().all(|entity| match entity {
                FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path) => {
                    path.role == ExtrusionRole::Ironing
                }
                FillExtrusionEntity::VariableWidth(_) => false,
            })
    }

    /// `FillBase.cpp:203-205,221-223`: fixed-order and flow-calibration
    /// collections cannot be reordered and their paths cannot be reversed.
    pub(in crate::project_slice) fn set_reverse(&mut self) {
        self.no_sort = true;
        self.entities = std::mem::take(&mut self.entities)
            .into_iter()
            .map(FillExtrusionEntity::set_reverse)
            .collect();
    }
}

impl FillExtrusionEntity {
    fn set_reverse(self) -> Self {
        match self {
            Self::Path(path) => Self::Oriented(path),
            Self::Oriented(path) => Self::Oriented(path),
            Self::VariableWidth(GapFillEntity::Path(mut path)) => {
                path.can_reverse = false;
                Self::VariableWidth(GapFillEntity::Path(path))
            }
            Self::VariableWidth(GapFillEntity::Loop(mut paths)) => {
                for path in &mut paths {
                    path.can_reverse = false;
                }
                Self::VariableWidth(GapFillEntity::Loop(paths))
            }
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub(in crate::project_slice) struct LayerFillEntities {
    pub(in crate::project_slice) perimeters: Vec<ExtrusionEntityCollection>,
    pub(in crate::project_slice) perimeter_ranges: Vec<std::ops::Range<usize>>,
    pub(in crate::project_slice) collections: Vec<FillExtrusionCollection>,
    pub(in crate::project_slice) collection_ranges: Vec<(usize, std::ops::Range<usize>)>,
    pub(in crate::project_slice) thin_fills: Vec<GapFillEntity>,
    pub(in crate::project_slice) thin_fill_ranges: Vec<std::ops::Range<usize>>,
}

impl LayerFillEntities {
    pub(in crate::project_slice) fn region_collections(
        &self,
        region_index: usize,
    ) -> impl Iterator<Item = &FillExtrusionCollection> {
        self.collection_ranges
            .iter()
            .filter(move |(region, _)| *region == region_index)
            .flat_map(|(_, range)| &self.collections[range.clone()])
    }

    pub(in crate::project_slice) fn region_perimeters(
        &self,
        region_index: usize,
    ) -> &[ExtrusionEntityCollection] {
        &self.perimeters[self.perimeter_ranges[region_index].clone()]
    }
}
