//! Converts parsed slicedata entities into the classic print-state vocabulary.
//!
//! Native load accepts payloads Ares cannot faithfully represent; those fail
//! with a typed error naming the field and the upstream reader line rather
//! than silently falling back.

use crate::geometry::{ExPolygon, Point, Polygon};
use crate::project_slice::{
    fill_entities::{FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath},
    perimeters::classic::{
        chained_loops::{ExtrusionLoop, ExtrusionLoopRole},
        entity_collections::{
            ExtrusionEntity, ExtrusionEntityCollection, ExtrusionMultiPath, OrderedExtrusionLoop,
        },
        gap_extrusion::GapFillEntity,
        materialize::{ExtrusionPath, ExtrusionRole as ClassicRole, Point3, Polyline3},
    },
    region_slices::{RegionSurface, RegionSurfaceKind, SurfaceLoad},
};

mod support;
use crate::project_slice::group_fills::prebaked_flow_ratio;
use crate::{ExtrusionRole, RegionOptions, SliceError};
pub(super) use support::support_fills;

use super::super::model::{
    SliceDataEntity, SliceDataExPolygon, SliceDataPath, SliceDataPoint, SliceDataSurface,
};

fn unsupported(message: impl Into<String>) -> SliceError {
    SliceError::UnsupportedProjectFeature(message.into())
}

fn point(value: &SliceDataPoint) -> Point {
    Point::new(value.x, value.y)
}

pub(super) fn expolygon(value: &SliceDataExPolygon) -> ExPolygon {
    let contour = Polygon::new(value.contour.iter().map(point).collect());
    let holes = value
        .holes
        .iter()
        .map(|hole| Polygon::new(hole.iter().map(point).collect()))
        .collect();
    ExPolygon::new(contour, holes)
}

pub(super) fn surface(value: &SliceDataSurface) -> Result<RegionSurface, SliceError> {
    let kind = match value.surface_type {
        0 => RegionSurfaceKind::Top,
        1 => RegionSurfaceKind::Bottom,
        2 => RegionSurfaceKind::BottomBridge,
        4 => RegionSurfaceKind::Internal,
        5 => RegionSurfaceKind::InternalSolid,
        6 => RegionSurfaceKind::InternalBridge,
        8 => RegionSurfaceKind::InternalVoid,
        kind => {
            return Err(unsupported(format!(
                "slicedata field 'surface_type' value {kind} is not representable \
                 (Surface.hpp:16, Print.cpp:6295-6303)"
            )));
        }
    };
    Ok(RegionSurface::from_loaded(
        kind,
        expolygon(&value.expolygon),
        SurfaceLoad {
            thickness: value.thickness,
            thickness_layers: value.thickness_layers,
            bridge_angle: value.bridge_angle,
            extra_perimeters: value.extra_perimeters,
        },
    ))
}

fn check_no_extrusion(path: &SliceDataPath) -> Result<(), SliceError> {
    if path.no_extrusion {
        return Err(unsupported(
            "slicedata field 'no_extrusion' is not representable \
             (Print.cpp:6353, ExtrusionEntity.hpp:318-319)",
        ));
    }
    Ok(())
}

fn classic_role(role: u8) -> Result<ClassicRole, SliceError> {
    match role {
        1 => Ok(ClassicRole::Perimeter),
        2 => Ok(ClassicRole::ExternalPerimeter),
        3 => Ok(ClassicRole::OverhangPerimeter),
        4 => Ok(ClassicRole::InternalInfill),
        5 => Ok(ClassicRole::SolidInfill),
        6 => Ok(ClassicRole::TopSolidInfill),
        7 => Ok(ClassicRole::BottomSurface),
        11 => Ok(ClassicRole::GapFill),
        role => Err(unsupported(format!(
            "slicedata field 'role' value {role} is not representable in classic \
             perimeters (ExtrusionEntity.hpp:26-40, Print.cpp:6352)"
        ))),
    }
}

fn fill_role(role: u8) -> Result<ExtrusionRole, SliceError> {
    match role {
        0 => Ok(ExtrusionRole::None),
        1 => Ok(ExtrusionRole::Perimeter),
        2 => Ok(ExtrusionRole::ExternalPerimeter),
        3 => Ok(ExtrusionRole::OverhangPerimeter),
        4 => Ok(ExtrusionRole::InternalInfill),
        5 => Ok(ExtrusionRole::SolidInfill),
        6 => Ok(ExtrusionRole::TopSolidInfill),
        7 => Ok(ExtrusionRole::BottomSurface),
        8 => Ok(ExtrusionRole::Ironing),
        9 => Ok(ExtrusionRole::BridgeInfill),
        10 => Ok(ExtrusionRole::InternalBridgeInfill),
        11 => Ok(ExtrusionRole::GapFill),
        12 => Ok(ExtrusionRole::Skirt),
        13 => Ok(ExtrusionRole::Brim),
        14 => Ok(ExtrusionRole::SupportMaterial),
        15 => Ok(ExtrusionRole::SupportMaterialInterface),
        16 => Ok(ExtrusionRole::SupportTransition),
        17 => Ok(ExtrusionRole::WipeTower),
        18 => Ok(ExtrusionRole::Custom),
        19 => Ok(ExtrusionRole::Mixed),
        role => Err(unsupported(format!(
            "slicedata field 'role' value {role} is not representable \
             (ExtrusionEntity.hpp:26-40, Print.cpp:6352)"
        ))),
    }
}

fn loop_role(role: u8) -> Result<ExtrusionLoopRole, SliceError> {
    match role {
        0 => Ok(ExtrusionLoopRole::Default),
        1 => Ok(ExtrusionLoopRole::Hole),
        2 => Ok(ExtrusionLoopRole::Internal),
        role => Err(unsupported(format!(
            "slicedata field 'loop_role' value {role} is not representable \
             (ExtrusionEntity.hpp:52-59, Print.cpp:6390)"
        ))),
    }
}

fn polyline(path: &SliceDataPath) -> Polyline3 {
    Polyline3 {
        points: path
            .polyline
            .iter()
            .map(|point| Point3 {
                x: point[0],
                y: point[1],
                z: point[2],
            })
            .collect(),
        fitting: Vec::new(),
    }
}

fn classic_path(path: &SliceDataPath) -> Result<ExtrusionPath, SliceError> {
    check_no_extrusion(path)?;
    Ok(ExtrusionPath {
        z_kind: None,
        polyline: polyline(path),
        role: classic_role(path.role)?,
        can_reverse: true,
        mm3_per_mm: path.mm3_per_mm,
        width: path.width,
        height: path.height,
    })
}

fn fill_path(
    path: &SliceDataPath,
    region: &RegionOptions,
) -> Result<FillExtrusionPath, SliceError> {
    check_no_extrusion(path)?;
    let role = fill_role(path.role)?;
    Ok(FillExtrusionPath {
        polyline: polyline(path),
        z_contoured: false,
        role,
        mm3_per_mm: path.mm3_per_mm * prebaked_flow_ratio(region, role),
        width: path.width,
        height: path.height,
    })
}

fn single_path<'a>(
    paths: &'a [SliceDataPath],
    field: &str,
    citation: &str,
) -> Result<&'a SliceDataPath, SliceError> {
    match paths {
        [path] => Ok(path),
        _ => Err(unsupported(format!(
            "slicedata field '{field}' must contain exactly one path ({citation})"
        ))),
    }
}

fn classic_entity(entity: &SliceDataEntity) -> Result<ExtrusionEntity, SliceError> {
    match entity {
        SliceDataEntity::Path(paths) => {
            let path = single_path(paths, "perimeters.paths", "ExtrusionEntity.hpp:551-580")?;
            Ok(ExtrusionEntity::Path(classic_path(path)?))
        }
        SliceDataEntity::MultiPath(paths) => Ok(ExtrusionEntity::MultiPath(ExtrusionMultiPath {
            paths: paths
                .iter()
                .map(classic_path)
                .collect::<Result<Vec<_>, _>>()?,
            inset_idx: -1,
        })),
        SliceDataEntity::Loop {
            loop_role: role,
            paths,
        } => Ok(ExtrusionEntity::Loop(OrderedExtrusionLoop {
            unsupported_distance: None,
            extrusion_loop: ExtrusionLoop {
                paths: paths
                    .iter()
                    .map(classic_path)
                    .collect::<Result<Vec<_>, _>>()?,
                role: loop_role(*role)?,
                print_after_infill: false,
            },
            inset_idx: -1,
            pre_seam_polyline: None,
        })),
        SliceDataEntity::Collection { .. } => Err(unsupported(
            "slicedata field 'perimeters.entities' contains a nested collection \
             (Print.cpp:6400-6417)",
        )),
    }
}

pub(super) fn perimeters(
    value: &SliceDataEntity,
) -> Result<Vec<ExtrusionEntityCollection>, SliceError> {
    let SliceDataEntity::Collection { no_sort, entities } = value else {
        return Err(unsupported(
            "slicedata field 'perimeters' must be a collection (Print.cpp:6490-6503)",
        ));
    };
    if *no_sort {
        return Err(unsupported(
            "slicedata field 'perimeters.no_sort' is not representable \
             (Print.cpp:6406)",
        ));
    }
    entities
        .iter()
        .enumerate()
        .map(|(source_order, entity)| {
            let SliceDataEntity::Collection { no_sort, entities } = entity else {
                return Err(unsupported(
                    "slicedata field 'perimeters.entities' must contain collections \
                     (Print.cpp:6503-6516)",
                ));
            };
            if *no_sort {
                return Err(unsupported(
                    "slicedata field 'perimeters.no_sort' is not representable \
                     (Print.cpp:6406)",
                ));
            }
            Ok(ExtrusionEntityCollection {
                entities: entities
                    .iter()
                    .map(classic_entity)
                    .collect::<Result<Vec<_>, _>>()?,
                source_order,
            })
        })
        .collect()
}

fn fill_entity(
    entity: &SliceDataEntity,
    region: &RegionOptions,
) -> Result<FillExtrusionEntity, SliceError> {
    match entity {
        SliceDataEntity::Path(paths) => {
            let path = single_path(paths, "fills.paths", "ExtrusionEntity.hpp:551-580")?;
            Ok(FillExtrusionEntity::Path(fill_path(path, region)?))
        }
        SliceDataEntity::MultiPath(_) | SliceDataEntity::Loop { .. } => Err(unsupported(
            "slicedata field 'fills.entities' contains an unrepresentable fill \
             entity form (ExtrusionEntity.hpp:551-580, Print.cpp:6400-6417)",
        )),
        SliceDataEntity::Collection { .. } => Err(unsupported(
            "slicedata field 'fills.entities' contains a nested collection \
             (Print.cpp:6400-6417)",
        )),
    }
}

pub(super) fn fill_collections(
    value: &SliceDataEntity,
    region: &RegionOptions,
) -> Result<Vec<FillExtrusionCollection>, SliceError> {
    let SliceDataEntity::Collection { no_sort, entities } = value else {
        return Err(unsupported(
            "slicedata field 'fills' must be a collection (Print.cpp:6517-6531)",
        ));
    };
    if *no_sort {
        return Err(unsupported(
            "slicedata field 'fills.no_sort' is not representable (Print.cpp:6406)",
        ));
    }
    entities
        .iter()
        .map(|entity| {
            let SliceDataEntity::Collection { no_sort, entities } = entity else {
                return Err(unsupported(
                    "slicedata field 'fills.entities' must contain collections \
                     (Print.cpp:6517-6531)",
                ));
            };
            Ok(FillExtrusionCollection {
                entities: entities
                    .iter()
                    .map(|entity| fill_entity(entity, region))
                    .collect::<Result<Vec<_>, _>>()?,
                no_sort: *no_sort,
            })
        })
        .collect()
}

fn thin_entity(entity: &SliceDataEntity) -> Result<GapFillEntity, SliceError> {
    match entity {
        SliceDataEntity::Path(paths) => {
            let path = single_path(paths, "thin_fills.paths", "ExtrusionEntity.hpp:551-580")?;
            Ok(GapFillEntity::Path(classic_path(path)?))
        }
        SliceDataEntity::Loop {
            loop_role: role,
            paths,
        } => {
            let _ = loop_role(*role)?;
            Ok(GapFillEntity::Loop(
                paths
                    .iter()
                    .map(classic_path)
                    .collect::<Result<Vec<_>, _>>()?,
            ))
        }
        SliceDataEntity::MultiPath(_) | SliceDataEntity::Collection { .. } => Err(unsupported(
            "slicedata field 'thin_fills.entities' contains an unrepresentable \
             entity form (Print.cpp:6090-6140)",
        )),
    }
}

pub(super) fn thin_fills(value: &SliceDataEntity) -> Result<Vec<GapFillEntity>, SliceError> {
    let SliceDataEntity::Collection { no_sort, entities } = value else {
        return Err(unsupported(
            "slicedata field 'thin_fills' must be a collection (Print.cpp:6090-6140)",
        ));
    };
    if *no_sort {
        return Err(unsupported(
            "slicedata field 'thin_fills.no_sort' is not representable \
             (Print.cpp:6406)",
        ));
    }
    entities.iter().map(thin_entity).collect()
}
