//! ContourZ.cpp:162-243: eligible perimeter and fill entity traversal.
use super::{
    mesh::IndexedMesh,
    path::{self, Context},
};
use crate::project_slice::perimeters::classic::{
    entity_collections::{ExtrusionEntity, ExtrusionEntityCollection},
    materialize::{ExtrusionPath, ExtrusionRole, ZKind},
};
pub(super) fn collection(
    collection: &mut ExtrusionEntityCollection,
    mesh: &IndexedMesh,
    context: &Context<'_>,
) {
    for entity in &mut collection.entities {
        match entity {
            ExtrusionEntity::Loop(loop_) => {
                for item in &mut loop_.extrusion_loop.paths {
                    apply(item, mesh, context);
                }
            }
            ExtrusionEntity::MultiPath(multi) => {
                for item in &mut multi.paths {
                    apply(item, mesh, context);
                }
            }
            ExtrusionEntity::Path(item) => apply(item, mesh, context),
        }
    }
}
fn apply(path: &mut ExtrusionPath, mesh: &IndexedMesh, context: &Context<'_>) {
    if path.z_kind == Some(ZKind::Planar) {
        return;
    }
    let role = match path.role {
        ExtrusionRole::ExternalPerimeter => crate::ExtrusionRole::ExternalPerimeter,
        ExtrusionRole::Perimeter => crate::ExtrusionRole::Perimeter,
        ExtrusionRole::TopSolidInfill => crate::ExtrusionRole::TopSolidInfill,
        ExtrusionRole::OverhangPerimeter
        | ExtrusionRole::GapFill
        | ExtrusionRole::InternalInfill
        | ExtrusionRole::SolidInfill
        | ExtrusionRole::BottomSurface => return,
    };
    if let Some(points) = path::contour(&path.polyline.points, role, path.width, mesh, context) {
        path.polyline.points = points;
        path.polyline.fitting.clear();
        path.z_kind = Some(ZKind::Contoured);
    }
}

pub(super) fn prepare_layer(
    layer: &mut crate::project_slice::fill_entities::LayerFillEntities,
    planned: &crate::project_slice::layers::PlannedLayer,
    regions: &[crate::project_slice::region_slices::PostRegion],
    mesh: &IndexedMesh,
    scale: crate::geometry::CoordinateScale,
) {
    for (region_index, region) in regions.iter().enumerate() {
        let options = region.as_parts().1;
        if !options.zaa_enabled.0 {
            continue;
        }
        let context = Context {
            region: options,
            slice_z: planned.slice_z,
            print_z: planned.print_z,
            layer_height: planned.height,
            scale,
        };
        for (_, range) in layer
            .collection_ranges
            .iter()
            .filter(|(owner, _)| *owner == region_index)
        {
            // ContourZ.cpp:232-240,248 + ExtrusionEntityCollection.hpp:64-71:
            // skip top-level fill entries whose computed collection role is not
            // TopSolidInfill, Ironing, Perimeter, ExternalPerimeter, or Mixed.
            for entity in layer.collections[range.clone()]
                .iter_mut()
                .filter(|item| fill_collection_eligible(item))
                .flat_map(|item| &mut item.entities)
            {
                fill(entity, mesh, &context);
            }
        }
        for item in &mut layer.perimeters[layer.perimeter_ranges[region_index].clone()] {
            // ContourZ.cpp:232-240,249 + ExtrusionEntityCollection.hpp:64-71 +
            // ExtrusionEntity.hpp:438,512: skip top-level perimeter entries whose
            // computed collection role is not Perimeter, ExternalPerimeter, or Mixed.
            if perimeter_collection_eligible(item) {
                collection(item, mesh, &context);
            }
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum CollectionRole<R> {
    None,
    Single(R),
    Mixed,
}

fn fold_role<R: Copy + Eq>(
    current: CollectionRole<R>,
    next: CollectionRole<R>,
) -> CollectionRole<R> {
    if current == CollectionRole::None || current == next {
        next
    } else {
        CollectionRole::Mixed
    }
}

fn fill_collection_eligible(
    collection: &crate::project_slice::fill_entities::FillExtrusionCollection,
) -> bool {
    use crate::project_slice::{
        fill_entities::FillExtrusionEntity, perimeters::classic::gap_extrusion::GapFillEntity,
    };
    let mut role = CollectionRole::None;
    for entity in &collection.entities {
        let entity_role = match entity {
            FillExtrusionEntity::Path(item) | FillExtrusionEntity::Oriented(item) => {
                CollectionRole::Single(item.role)
            }
            FillExtrusionEntity::VariableWidth(GapFillEntity::Path(item)) => {
                CollectionRole::Single(public_role(item.role))
            }
            FillExtrusionEntity::VariableWidth(GapFillEntity::Loop(paths)) => {
                paths.first().map_or(CollectionRole::None, |item| {
                    CollectionRole::Single(public_role(item.role))
                })
            }
        };
        role = fold_role(role, entity_role);
    }
    matches!(
        role,
        CollectionRole::Single(
            crate::ExtrusionRole::TopSolidInfill
                | crate::ExtrusionRole::Ironing
                | crate::ExtrusionRole::Perimeter
                | crate::ExtrusionRole::ExternalPerimeter
        ) | CollectionRole::Mixed
    )
}

const fn public_role(role: ExtrusionRole) -> crate::ExtrusionRole {
    match role {
        ExtrusionRole::ExternalPerimeter => crate::ExtrusionRole::ExternalPerimeter,
        ExtrusionRole::Perimeter => crate::ExtrusionRole::Perimeter,
        ExtrusionRole::OverhangPerimeter => crate::ExtrusionRole::OverhangPerimeter,
        ExtrusionRole::GapFill => crate::ExtrusionRole::GapFill,
        ExtrusionRole::InternalInfill => crate::ExtrusionRole::InternalInfill,
        ExtrusionRole::SolidInfill => crate::ExtrusionRole::SolidInfill,
        ExtrusionRole::TopSolidInfill => crate::ExtrusionRole::TopSolidInfill,
        ExtrusionRole::BottomSurface => crate::ExtrusionRole::BottomSurface,
    }
}

fn perimeter_collection_eligible(collection: &ExtrusionEntityCollection) -> bool {
    let mut role = CollectionRole::None;
    for entity in &collection.entities {
        let entity_role = match entity {
            ExtrusionEntity::Path(item) => CollectionRole::Single(item.role),
            ExtrusionEntity::Loop(loop_) => loop_
                .extrusion_loop
                .paths
                .first()
                .map_or(CollectionRole::None, |item| {
                    CollectionRole::Single(item.role)
                }),
            ExtrusionEntity::MultiPath(multi) => {
                multi.paths.first().map_or(CollectionRole::None, |item| {
                    CollectionRole::Single(item.role)
                })
            }
        };
        role = fold_role(role, entity_role);
    }
    matches!(
        role,
        CollectionRole::Single(ExtrusionRole::Perimeter | ExtrusionRole::ExternalPerimeter)
            | CollectionRole::Mixed
    )
}

fn fill(
    entity: &mut crate::project_slice::fill_entities::FillExtrusionEntity,
    mesh: &IndexedMesh,
    context: &Context<'_>,
) {
    use crate::project_slice::{
        fill_entities::FillExtrusionEntity, perimeters::classic::gap_extrusion::GapFillEntity,
    };
    match entity {
        FillExtrusionEntity::Path(item) | FillExtrusionEntity::Oriented(item) => {
            if let Some(points) =
                path::contour(&item.polyline.points, item.role, item.width, mesh, context)
            {
                item.polyline.points = points;
                item.polyline.fitting.clear();
                item.z_contoured = true;
            }
        }
        FillExtrusionEntity::VariableWidth(GapFillEntity::Path(item)) => apply(item, mesh, context),
        FillExtrusionEntity::VariableWidth(GapFillEntity::Loop(paths)) => {
            for item in paths {
                apply(item, mesh, context);
            }
        }
    }
}
