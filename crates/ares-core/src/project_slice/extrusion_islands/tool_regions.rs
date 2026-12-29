//! `ToolOrdering::collect_extruders` role presence before fill flattening.

use crate::ExtrusionRole;
use crate::project_slice::{
    fill_entities::{FillExtrusionCollection, FillExtrusionEntity, LayerFillEntities},
    perimeters::classic::{
        entity_collections::{ExtrusionEntity, ExtrusionEntityCollection},
        gap_extrusion::GapFillEntity,
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::project_slice) struct FillCollectionUsage {
    pub(in crate::project_slice) role: ExtrusionRole,
    pub(in crate::project_slice) has_infill: bool,
    pub(in crate::project_slice) has_solid_infill: bool,
    pub(in crate::project_slice) all_gap_fill: bool,
}

pub(in crate::project_slice) fn fill_collection_usage(
    collection: &FillExtrusionCollection,
) -> FillCollectionUsage {
    let mut role = ExtrusionRole::None;
    let mut has_infill = false;
    let mut has_solid_infill = false;
    let mut all_gap_fill = !collection.entities.is_empty();
    for entity in &collection.entities {
        let next = fill_role(entity);
        all_gap_fill &= next == ExtrusionRole::GapFill;
        has_infill |= next.is_infill();
        has_solid_infill |= next.is_solid_infill();
        role = match (role, next) {
            (_, ExtrusionRole::GapFill) => role,
            (ExtrusionRole::None, _) => next,
            _ if role == next => role,
            _ => ExtrusionRole::Mixed,
        };
    }
    FillCollectionUsage {
        role,
        has_infill,
        has_solid_infill,
        all_gap_fill,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::project_slice) struct RegionToolUsage {
    pub(in crate::project_slice) perimeters: bool,
    pub(in crate::project_slice) inner_wall: bool,
    /// Some collection takes the outer wall filament (`region_filament`,
    /// `ToolOrdering.cpp:162-165`).
    pub(in crate::project_slice) outer_wall_collection: bool,
    /// Some collection holds inner walls only and takes their filament.
    pub(in crate::project_slice) inner_wall_collection: bool,
    pub(in crate::project_slice) outer_wall_fill: bool,
    pub(in crate::project_slice) gap_fill_only: bool,
    pub(in crate::project_slice) internal_solid: bool,
    pub(in crate::project_slice) top: bool,
    pub(in crate::project_slice) bottom: bool,
    pub(in crate::project_slice) infill: bool,
}

impl RegionToolUsage {
    /// `LayerRegion::has_extrusions` (`Layer.hpp:205`) for first-layer brim owner fallback.
    pub(in crate::project_slice) const fn has_extrusions(&self) -> bool {
        self.perimeters
            || self.outer_wall_fill
            || self.internal_solid
            || self.top
            || self.bottom
            || self.infill
    }

    fn record(&mut self, role: ExtrusionRole) {
        if matches!(role, ExtrusionRole::TopSolidInfill | ExtrusionRole::Ironing) {
            self.top = true;
        } else if role == ExtrusionRole::BottomSurface {
            self.bottom = true;
        } else if role.is_solid_infill() {
            self.internal_solid = true;
        } else if role != ExtrusionRole::None {
            self.infill = true;
        }
    }

    fn record_collection(&mut self, usage: FillCollectionUsage) {
        if !usage.has_infill {
            self.outer_wall_fill = true;
            self.gap_fill_only |= usage.all_gap_fill;
        } else if !usage.has_solid_infill {
            self.infill = true;
        } else if matches!(
            usage.role,
            ExtrusionRole::TopSolidInfill | ExtrusionRole::Ironing
        ) {
            self.top = true;
        } else if usage.role == ExtrusionRole::BottomSurface {
            self.bottom = true;
        } else {
            self.internal_solid = true;
        }
    }
}

pub(in crate::project_slice) fn wall_role(entity: &ExtrusionEntity) -> ExtrusionRole {
    let role = match entity {
        ExtrusionEntity::Loop(entity) => entity.extrusion_loop.paths[0].role,
        ExtrusionEntity::MultiPath(entity) => entity.paths[0].role,
        ExtrusionEntity::Path(entity) => entity.role,
    };
    use crate::project_slice::perimeters::classic::materialize::ExtrusionRole as WallRole;
    match role {
        WallRole::ExternalPerimeter => ExtrusionRole::ExternalPerimeter,
        WallRole::Perimeter => ExtrusionRole::Perimeter,
        WallRole::OverhangPerimeter => ExtrusionRole::OverhangPerimeter,
        WallRole::GapFill => ExtrusionRole::GapFill,
        WallRole::InternalInfill => ExtrusionRole::InternalInfill,
        WallRole::SolidInfill => ExtrusionRole::SolidInfill,
        WallRole::TopSolidInfill => ExtrusionRole::TopSolidInfill,
        WallRole::BottomSurface => ExtrusionRole::BottomSurface,
    }
}

pub(in crate::project_slice) fn is_inner_wall(entity: &ExtrusionEntity) -> bool {
    match entity.inset_idx() {
        ..0 => wall_role(entity) == ExtrusionRole::Perimeter,
        inset => inset > 0,
    }
}

pub(super) fn collect(layer: &LayerFillEntities) -> Vec<RegionToolUsage> {
    let mut regions = layer
        .perimeter_ranges
        .iter()
        .map(|range| {
            let walls = &layer.perimeters[range.clone()];
            let inner_only = |collection: &ExtrusionEntityCollection| {
                collection.entities.iter().all(is_inner_wall)
            };
            RegionToolUsage {
                perimeters: !range.is_empty(),
                inner_wall: walls
                    .iter()
                    .flat_map(|collection| &collection.entities)
                    .any(is_inner_wall),
                outer_wall_collection: !walls.iter().all(inner_only),
                inner_wall_collection: walls.iter().any(inner_only),
                ..RegionToolUsage::default()
            }
        })
        .collect::<Vec<_>>();
    for (region, range) in &layer.collection_ranges {
        for collection in &layer.collections[range.clone()] {
            if collection.entities.is_empty() {
                continue;
            }
            regions[*region].record_collection(fill_collection_usage(collection));
        }
    }
    // `Fill.cpp:1528–1537` wraps each thin fill independently.
    // `ToolOrdering.cpp:160–163` selects the outer wall for standalone GapFill.
    for (region, range) in layer.thin_fill_ranges.iter().enumerate() {
        for entity in &layer.thin_fills[range.clone()] {
            let role = gap_role(entity);
            if role == ExtrusionRole::GapFill {
                regions[region].outer_wall_fill = true;
                regions[region].gap_fill_only = true;
            } else {
                regions[region].record(role);
            }
        }
    }
    regions
}

pub(in crate::project_slice) fn fill_role(entity: &FillExtrusionEntity) -> ExtrusionRole {
    match entity {
        FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path) => path.role,
        FillExtrusionEntity::VariableWidth(entity) => gap_role(entity),
    }
}

pub(in crate::project_slice) fn gap_role(entity: &GapFillEntity) -> ExtrusionRole {
    use crate::project_slice::perimeters::classic::materialize::ExtrusionRole as Role;
    let role = match entity {
        GapFillEntity::Path(path) => path.role,
        GapFillEntity::Loop(paths) => paths[0].role,
    };
    match role {
        Role::ExternalPerimeter => ExtrusionRole::ExternalPerimeter,
        Role::Perimeter => ExtrusionRole::Perimeter,
        Role::OverhangPerimeter => ExtrusionRole::OverhangPerimeter,
        Role::GapFill => ExtrusionRole::GapFill,
        Role::InternalInfill => ExtrusionRole::InternalInfill,
        Role::SolidInfill => ExtrusionRole::SolidInfill,
        Role::TopSolidInfill => ExtrusionRole::TopSolidInfill,
        Role::BottomSurface => ExtrusionRole::BottomSurface,
    }
}
