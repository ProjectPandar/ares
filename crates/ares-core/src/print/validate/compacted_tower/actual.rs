//! Post-plan compacted tower clearance from actual extrusions (`Print.cpp:1499–1584`).

use super::{EPSILON, MESSAGE, geometry};
use crate::{
    Project, SliceError,
    geometry::{CoordinateScale, Point, Polygon, convex_hull},
    project::effective_config::types::BoundedResolvedProjectConfig,
};

pub(crate) struct ActualLayer {
    pub(crate) sparse: bool,
    pub(crate) layer_height: f32,
    pub(crate) print_z: f32,
    pub(crate) points: Vec<[f32; 2]>,
}

pub(crate) struct ActualTowerInput {
    pub(crate) type1: bool,
    pub(crate) rib_offset: [f32; 2],
    pub(crate) layers: Vec<Option<ActualLayer>>,
}

pub(crate) fn validate_actual(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    scale: CoordinateScale,
    input: &ActualTowerInput,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    if input.layers.is_empty() || resolved.objects.is_empty() {
        return Ok(());
    }
    let tower_z =
        compute_compacted_wipe_tower_z(&input.layers, settings.printer.remaining.z_offset.0 as f32);
    let (tower_x, tower_y) = geometry::tower_xy(project, settings);
    let (sin, cos) = settings
        .process
        .print
        .wipe_tower_rotation_angle
        .0
        .to_radians()
        .sin_cos();
    let rib = [
        f64::from(input.rib_offset[0]),
        f64::from(input.rib_offset[1]),
    ];
    let mut tower_pts = Vec::new();
    for layer in input.layers.iter().flatten() {
        if layer.sparse {
            continue;
        }
        for &[px, py] in &layer.points {
            let (px, py) = (f64::from(px), f64::from(py));
            let (x, y) = if input.type1 {
                (
                    cos * px - sin * py + tower_x + rib[0],
                    sin * px + cos * py + tower_y + rib[1],
                )
            } else {
                let rx = px + rib[0];
                let ry = py + rib[1];
                (cos * rx - sin * ry + tower_x, sin * rx + cos * ry + tower_y)
            };
            tower_pts.push(Point::new(
                geometry::scaled(scale, x, true)?,
                geometry::scaled(scale, y, true)?,
            ));
        }
    }
    if tower_pts.is_empty() {
        return Ok(());
    }
    let hull = Polygon::new(convex_hull(&tower_pts));
    let Some(zone) = geometry::zone(settings, scale, hull)? else {
        return Ok(());
    };
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        let top = geometry::object_top(source, scale)?;
        for index in object
            .print_objects
            .iter()
            .flat_map(|object| &object.instance_indices)
        {
            let instance =
                geometry::instance_hull(source, source.instances()[*index].transform(), scale)?;
            if instance.points().is_empty() {
                continue;
            }
            let mut max_rise = 0.0_f64;
            for (i, layer) in input.layers.iter().enumerate() {
                let Some(layer) = layer else {
                    continue;
                };
                if layer.sparse {
                    continue;
                }
                let rise = top.min(f64::from(layer.print_z)) - f64::from(tower_z[i]);
                if rise > max_rise {
                    max_rise = rise;
                }
            }
            let allowed = geometry::allowed_rise(&zone, &instance, max_rise, scale)?;
            if max_rise > allowed + EPSILON {
                return Err(SliceError::Slicing {
                    message: MESSAGE.to_owned(),
                    plate_index: project.first_plate_id(),
                    layer_height: f64::from(settings.process.object.layer_height.0 as f32),
                    wall_loops: settings.process.region.wall_loops.0,
                    sparse_infill_density: f64::from(
                        settings.process.region.sparse_infill_density.0 as f32,
                    ),
                });
            }
        }
    }
    Ok(())
}

fn compute_compacted_wipe_tower_z(layers: &[Option<ActualLayer>], base_z: f32) -> Vec<f32> {
    let mut tower_z = vec![base_z; layers.len()];
    let mut last = base_z;
    for (i, layer) in layers.iter().enumerate() {
        if let Some(layer) = layer {
            if !layer.sparse {
                last += layer.layer_height;
            }
        }
        tower_z[i] = last;
    }
    tower_z
}
