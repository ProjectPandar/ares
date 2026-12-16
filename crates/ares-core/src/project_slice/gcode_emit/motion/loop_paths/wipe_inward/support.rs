//! `WipePathHelpers.hpp:12-21`, `.cpp:22-40`: inner targets and printed support.

use super::math::lines;
use crate::geometry::Line;
use crate::project_slice::island_print_order::IslandPrintEntity;
use crate::project_slice::perimeters::classic::{
    entity_collections::ExtrusionEntity, materialize::ExtrusionRole,
};

#[derive(Default)]
pub(in crate::project_slice::gcode_emit::motion) struct WipeInwardSupport {
    pub(super) printed_lines: Vec<Line>,
    pub(super) inner_lines: Vec<Line>,
    inner_lines_complete: bool,
}

impl WipeInwardSupport {
    pub(in crate::project_slice::gcode_emit::motion) fn has_inner(&self) -> bool {
        !self.inner_lines.is_empty()
    }

    pub(in crate::project_slice::gcode_emit::motion) fn collect_inner_targets(
        &mut self,
        perimeters: &[IslandPrintEntity],
    ) {
        for perimeter in perimeters {
            let IslandPrintEntity::Perimeter(collection) = perimeter else {
                unreachable!("perimeter phase contains only perimeter entities");
            };
            for entity in collection.entities.iter().filter(|entity| is_inner(entity)) {
                self.inner_lines.extend(lines(&entity.wipe_polyline()));
            }
        }
        self.inner_lines_complete = true;
    }

    pub(in crate::project_slice::gcode_emit::motion) fn append(
        &mut self,
        entity: &ExtrusionEntity,
    ) {
        let printed = lines(&entity.as_polyline());
        if !self.inner_lines_complete && is_inner(entity) {
            self.inner_lines.extend(lines(&entity.wipe_polyline()));
        }
        self.printed_lines.extend(printed);
    }
}

fn is_inner(entity: &ExtrusionEntity) -> bool {
    match entity {
        ExtrusionEntity::Loop(loop_) => loop_
            .extrusion_loop
            .paths
            .iter()
            .any(|path| path.role == ExtrusionRole::Perimeter),
        ExtrusionEntity::MultiPath(multi) => multi
            .paths
            .iter()
            .any(|path| path.role == ExtrusionRole::Perimeter),
        ExtrusionEntity::Path(path) => path.role == ExtrusionRole::Perimeter,
    }
}
