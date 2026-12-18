use std::cell::RefCell;

use crate::{
    CancelToken, SliceError,
    geometry::{CoordinateScale, Point},
    parallel::par_for_each_mut_try,
    project_slice::{
        fill_entities::FillExtrusionEntity,
        gcode_emit,
        island_print_order::{
            IslandPrintEntity, OrderedExtrusionLayer, PreparedPostIslandPrintOrder,
        },
        perimeters::classic::{
            entity_collections::ExtrusionEntity,
            gap_extrusion::GapFillEntity,
            materialize::{ExtrusionPath, ExtrusionRole as MaterializedRole, Point3, Polyline3},
        },
    },
};

thread_local! {
    static POINTS_SCRATCH: RefCell<Vec<(f64, f64)>> = const { RefCell::new(Vec::new()) };
}

pub(in crate::project_slice) fn apply(
    prepared: &mut PreparedPostIslandPrintOrder,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    cancel.check()?;
    let traversal = &prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let process = &traversal.resolved.views.full.process;
    // `LayerRegion::simplify_path` (`LayerRegion.cpp:1071-1100`): with arc
    // fitting enabled (and not in spiral mode) each path is arc-fitted
    // then DP-simplified; otherwise every path still gets a plain DP
    // simplify at the printer resolution — the phase never skips.
    let arc_fitting = if process.print.spiral_mode.0 {
        crate::ArcFittingMode::Disabled
    } else {
        process.gcode.enable_arc_fitting
    };
    let scale = traversal.scale;
    let tolerance = process.print.resolution.0;
    // PrintObject.cpp:1064,1082: walls and fills own their physical layer's paths.
    // Flatten across all (object, layer) pairs to avoid per-object synchronization barriers.
    let mut all_layers = prepared
        .objects
        .iter_mut()
        .flat_map(|layers| layers.iter_mut())
        .collect::<Vec<_>>();
    par_for_each_mut_try(&mut all_layers, cancel, |_, layer| {
        POINTS_SCRATCH.with_borrow_mut(|scratch| {
            for island in &mut layer.islands {
                cancel.check()?;
                simplify_island(&mut island.entities, scale, tolerance, arc_fitting, scratch);
            }
            Ok(())
        })
    })?;
    cancel.check()
}

// OrcaSlicer libslic3r.h:91–92, in millimeters.
pub(super) const SUPPORT_RESOLUTION: f64 = 0.0375;

pub(in crate::project_slice) fn simplify_support_layers(
    layers: &mut [Vec<super::support_material::InstalledSupportLayer>],
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: bool,
) {
    let support_tolerance = if arc_fitting {
        SUPPORT_RESOLUTION
    } else {
        tolerance
    };
    let all_layers = layers
        .iter_mut()
        .flat_map(|layers| layers.iter_mut())
        .collect::<Vec<_>>();
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if all_layers.len() > 1 {
        use rayon::prelude::*;
        all_layers.into_par_iter().for_each(|layer| {
            simplify_support_layer(layer, scale, support_tolerance, arc_fitting);
        });
        return;
    }
    for layer in all_layers {
        simplify_support_layer(layer, scale, support_tolerance, arc_fitting);
    }
}

fn simplify_support_layer(
    layer: &mut super::support_material::InstalledSupportLayer,
    scale: CoordinateScale,
    support_tolerance: f64,
    arc_fitting: bool,
) {
    POINTS_SCRATCH.with_borrow_mut(|scratch| {
        for entity in &mut layer.support_fills {
            entity.for_each_path_mut(&mut |path| {
                simplify_polyline3(
                    &mut path.polyline,
                    scale,
                    support_tolerance,
                    arc_fitting,
                    scratch,
                );
            });
        }
    });
}

pub(in crate::project_slice) fn simplify_layers(
    layers: &mut [OrderedExtrusionLayer],
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: crate::ArcFittingMode,
) {
    POINTS_SCRATCH.with_borrow_mut(|scratch| {
        for island in layers.iter_mut().flat_map(|layer| &mut layer.islands) {
            simplify_island(&mut island.entities, scale, tolerance, arc_fitting, scratch);
        }
    });
}

fn simplify_island(
    entities: &mut [IslandPrintEntity],
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: crate::ArcFittingMode,
    scratch: &mut Vec<(f64, f64)>,
) {
    for entity in entities {
        match entity {
            IslandPrintEntity::Perimeter(collection) => {
                for path in collection
                    .entities
                    .iter_mut()
                    // `LayerRegion::simplify_multi_path` simplifies each
                    // sub-path exactly like a loop sub-path
                    // (`LayerRegion.cpp:1089-1125`).
                    .flat_map(|entity| match entity {
                        ExtrusionEntity::Loop(ordered) => &mut ordered.extrusion_loop.paths,
                        ExtrusionEntity::MultiPath(multi_path) => &mut multi_path.paths,
                        ExtrusionEntity::Path(path) => std::slice::from_mut(path),
                    })
                {
                    simplify_path3(path, scale, tolerance, arc_fitting, scratch);
                }
            }
            IslandPrintEntity::Fill(entity) => {
                simplify_fill_entity(entity, scale, tolerance, arc_fitting, scratch);
            }
            IslandPrintEntity::FillCollection(collection) => {
                for entity in &mut collection.entities {
                    simplify_fill_entity(entity, scale, tolerance, arc_fitting, scratch);
                }
            }
            IslandPrintEntity::Thin(entity) => {
                simplify_gap_entity(entity, scale, tolerance, arc_fitting, scratch);
            }
        }
    }
}

fn simplify_fill_entity(
    entity: &mut FillExtrusionEntity,
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: crate::ArcFittingMode,
    scratch: &mut Vec<(f64, f64)>,
) {
    match entity {
        FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path) => {
            // ExtrusionEntity.cpp:33-47: contour samples are already simplified.
            if path.z_contoured {
                return;
            }
            scratch.clear();
            scratch.extend(
                path.polyline
                    .points()
                    .iter()
                    .map(|point| (scale.unscale(point.x()), scale.unscale(point.y()))),
            );
            // LayerRegion.cpp (345efec64c7b):1104-1112.
            let arc_fitting = arc_fitting.fits(path.role == crate::ExtrusionRole::InternalInfill);
            let tolerance = if arc_fitting {
                fill_tolerance(path.role, tolerance)
            } else {
                tolerance
            };
            if arc_fitting {
                path.polyline.fitting =
                    gcode_emit::motion::simplify_points(scratch, tolerance, units_per_mm(scale));
            } else {
                gcode_emit::motion::simplify_linear_points(scratch, tolerance, units_per_mm(scale));
                path.polyline.fitting.clear();
            }
            path.polyline.points.clear();
            path.polyline.points.extend(scratch.iter().map(|&point| {
                let point = scaled_point(point, scale);
                Point3 {
                    x: point.x(),
                    y: point.y(),
                    z: 0,
                }
            }));
        }
        FillExtrusionEntity::VariableWidth(entity) => {
            simplify_gap_entity(entity, scale, tolerance, arc_fitting, scratch);
        }
    }
}

fn simplify_gap_entity(
    entity: &mut GapFillEntity,
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: crate::ArcFittingMode,
    scratch: &mut Vec<(f64, f64)>,
) {
    match entity {
        GapFillEntity::Path(path) => simplify_path3(path, scale, tolerance, arc_fitting, scratch),
        GapFillEntity::Loop(paths) => {
            for path in paths {
                simplify_path3(path, scale, tolerance, arc_fitting, scratch);
            }
        }
    }
}

fn fill_tolerance(role: crate::ExtrusionRole, configured: f64) -> f64 {
    if role == crate::ExtrusionRole::InternalInfill {
        0.04
    } else {
        configured
    }
}

fn units_per_mm(scale: CoordinateScale) -> f64 {
    scale.factor().recip()
}

fn scaled_point((x, y): (f64, f64), scale: CoordinateScale) -> Point {
    Point::new(
        (x / scale.factor()).round() as i64,
        (y / scale.factor()).round() as i64,
    )
}

fn simplify_path3(
    path: &mut ExtrusionPath,
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: crate::ArcFittingMode,
    scratch: &mut Vec<(f64, f64)>,
) {
    // Keep explicit-Z paths out of ordinary XY simplification.
    if path.z_kind.is_some() {
        return;
    }
    let is_sparse = path.role == MaterializedRole::InternalInfill;
    let fits = arc_fitting.fits(is_sparse);
    let tolerance = if fits && is_sparse { 0.04 } else { tolerance };
    simplify_polyline3(&mut path.polyline, scale, tolerance, fits, scratch);
}

fn simplify_polyline3(
    polyline: &mut Polyline3,
    scale: CoordinateScale,
    tolerance: f64,
    arc_fitting: bool,
    scratch: &mut Vec<(f64, f64)>,
) {
    let z = polyline.points[0].z;
    scratch.clear();
    scratch.extend(
        polyline
            .points
            .iter()
            .map(|point| (scale.unscale(point.x), scale.unscale(point.y))),
    );
    if arc_fitting {
        polyline.fitting =
            gcode_emit::motion::simplify_points(scratch, tolerance, units_per_mm(scale));
    } else {
        gcode_emit::motion::simplify_linear_points(scratch, tolerance, units_per_mm(scale));
        polyline.fitting.clear();
    }
    let factor = scale.factor();
    polyline.points.clear();
    polyline.points.extend(scratch.iter().map(|&(x, y)| Point3 {
        x: (x / factor).round() as i64,
        y: (y / factor).round() as i64,
        z,
    }));
}
