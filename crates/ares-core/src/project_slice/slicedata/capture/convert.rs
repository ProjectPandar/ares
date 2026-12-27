use crate::{
    ExtrusionRole,
    geometry::{BoundingBox, ExPolygon, Point, Polygon},
    project_slice::{
        fill_entities::{FillExtrusionEntity, FillExtrusionPath},
        perimeters::classic::{
            chained_loops::ExtrusionLoopRole,
            entity_collections::{ExtrusionEntity, ExtrusionEntityCollection},
            gap_extrusion::GapFillEntity,
            materialize::{ExtrusionPath, Point3},
        },
        region_slices::RegionSurface,
        support_material::{SupportExtrusionEntity, SupportExtrusionPath},
    },
};

use super::super::model::{
    SliceDataBBox, SliceDataEntity, SliceDataExPolygon, SliceDataPath, SliceDataPoint,
    SliceDataSurface,
};

pub(super) fn point(value: Point) -> SliceDataPoint {
    SliceDataPoint {
        x: value.x(),
        y: value.y(),
    }
}

fn polygon(value: &Polygon) -> Vec<SliceDataPoint> {
    value.points().iter().copied().map(point).collect()
}

pub(super) fn expolygon(value: &ExPolygon) -> SliceDataExPolygon {
    SliceDataExPolygon {
        contour: polygon(value.contour()),
        holes: value.holes().iter().map(polygon).collect(),
    }
}

pub(super) fn surface(value: &RegionSurface) -> SliceDataSurface {
    let (kind, expolygon_value, thickness, thickness_layers, bridge_angle, extra_perimeters) =
        value.as_parts();
    SliceDataSurface {
        expolygon: expolygon(expolygon_value),
        surface_type: kind as u8,
        thickness,
        thickness_layers,
        bridge_angle,
        extra_perimeters,
    }
}

fn bbox(value: Option<BoundingBox>) -> SliceDataBBox {
    let Some(bounds) = value else {
        return SliceDataBBox([0; 4]);
    };
    let min = bounds.min();
    let max = bounds.max();
    SliceDataBBox([min.x(), min.y(), max.x(), max.y()])
}

pub(super) fn expolygon_bbox(value: &ExPolygon) -> SliceDataBBox {
    bbox(BoundingBox::from_expolygon(value))
}

pub(super) fn expolygons_bbox(values: &[ExPolygon]) -> SliceDataBBox {
    bbox(BoundingBox::from_expolygons(values))
}

fn point3(value: Point3) -> [i64; 3] {
    [value.x, value.y, value.z]
}

fn materialize_path(value: &ExtrusionPath) -> SliceDataPath {
    let role: crate::ExtrusionRole = value.role.into();
    SliceDataPath {
        polyline: value.polyline.points.iter().copied().map(point3).collect(),
        mm3_per_mm: value.mm3_per_mm,
        width: value.width,
        height: value.height,
        role: role as u8,
        no_extrusion: false,
    }
}

fn fill_path(value: &FillExtrusionPath) -> SliceDataPath {
    let mm3_per_mm = match value.role {
        ExtrusionRole::BottomSurface | ExtrusionRole::InternalBridgeInfill => {
            crate::project_slice::perimeters::flow::ordinary_volume(value.width, value.height)
        }
        _ => value.mm3_per_mm,
    };
    SliceDataPath {
        polyline: value.polyline.points.iter().copied().map(point3).collect(),
        mm3_per_mm,
        width: value.width,
        height: value.height,
        role: value.role as u8,
        no_extrusion: false,
    }
}

fn loop_role(value: ExtrusionLoopRole) -> u8 {
    match value {
        ExtrusionLoopRole::Default => 0,
        ExtrusionLoopRole::Hole => 1,
        ExtrusionLoopRole::Internal => 2,
    }
}

fn gap_entity(value: &GapFillEntity) -> SliceDataEntity {
    match value {
        GapFillEntity::Path(path) => SliceDataEntity::Path(vec![materialize_path(path)]),
        GapFillEntity::Loop(paths) => SliceDataEntity::Loop {
            loop_role: 0,
            paths: paths.iter().map(materialize_path).collect(),
        },
    }
}

pub(super) fn fill_entity(value: &FillExtrusionEntity) -> SliceDataEntity {
    match value {
        FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path) => {
            SliceDataEntity::Path(vec![fill_path(path)])
        }
        FillExtrusionEntity::VariableWidth(entity) => gap_entity(entity),
    }
}

pub(super) fn extrusion_entity(value: &ExtrusionEntity) -> SliceDataEntity {
    match value {
        ExtrusionEntity::Loop(ordered) => SliceDataEntity::Loop {
            loop_role: loop_role(ordered.extrusion_loop.role),
            paths: ordered
                .extrusion_loop
                .paths
                .iter()
                .map(materialize_path)
                .collect(),
        },
        ExtrusionEntity::MultiPath(multi) => {
            SliceDataEntity::MultiPath(multi.paths.iter().map(materialize_path).collect())
        }
        ExtrusionEntity::Path(path) => SliceDataEntity::Path(vec![materialize_path(path)]),
    }
}

pub(super) fn extrusion_collection(value: &ExtrusionEntityCollection) -> SliceDataEntity {
    SliceDataEntity::Collection {
        no_sort: false,
        entities: value.entities.iter().map(extrusion_entity).collect(),
    }
}

pub(super) fn gap_collection(value: &GapFillEntity) -> SliceDataEntity {
    gap_entity(value)
}

fn support_path(value: &SupportExtrusionPath) -> SliceDataPath {
    SliceDataPath {
        polyline: value.polyline.points.iter().copied().map(point3).collect(),
        mm3_per_mm: value.mm3_per_mm,
        width: value.width,
        height: value.height,
        role: value.role as u8,
        no_extrusion: false,
    }
}

fn support_entity(value: &SupportExtrusionEntity) -> SliceDataEntity {
    match value {
        SupportExtrusionEntity::Path(path) => SliceDataEntity::Path(vec![support_path(path)]),
        SupportExtrusionEntity::Loop(path) => SliceDataEntity::Loop {
            loop_role: 0,
            paths: vec![support_path(path)],
        },
        SupportExtrusionEntity::MultiPath(paths) => {
            SliceDataEntity::MultiPath(paths.iter().map(support_path).collect())
        }
        SupportExtrusionEntity::NoSort(entities) => SliceDataEntity::Collection {
            no_sort: true,
            entities: entities.iter().map(support_entity).collect(),
        },
    }
}

pub(super) fn support_fills(values: &[SupportExtrusionEntity]) -> SliceDataEntity {
    SliceDataEntity::Collection {
        no_sort: false,
        entities: values.iter().map(support_entity).collect(),
    }
}
