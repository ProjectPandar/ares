//! `GCode.cpp::extrude_support` and the joined wipe of `extrude_multi_path`.

use super::{EmitState, LayerGeometry, features::PathProperties, local_cursor, path};
use crate::{
    ExtrusionRole, FloatOrPercent,
    geometry::{CoordinateScale, Point},
    project_slice::{
        perimeters::classic::shortest_path::{ChainEntity, chain_and_reorder_entities_const},
        support_material::{SupportExtrusionEntity, SupportExtrusionPath},
    },
};

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit) struct LayerAreas<'a> {
    /// Regionless SupportLayer spacing, in the route's scaled units
    /// (AvoidCrossingPerimeters.cpp:480-507), without an f32 mm round-trip.
    pub(in crate::project_slice::gcode_emit) scaled_default_perimeter_spacing: Option<f32>,
    /// The support layer's own `lslices`: empty for normal supports.
    pub(in crate::project_slice::gcode_emit) slices: &'a [crate::geometry::ExPolygon],
    /// Present on an unpaired normal-support layer, even with no object layer below it.
    pub(in crate::project_slice::gcode_emit) normal_support_below:
        Option<&'a [crate::geometry::ExPolygon]>,
    pub(in crate::project_slice::gcode_emit) islands: &'a [crate::geometry::ExPolygon],
    pub(in crate::project_slice::gcode_emit) tree_base: Option<&'a [crate::geometry::ExPolygon]>,
}

#[derive(Clone)]
enum SupportRef<'a> {
    Borrowed(&'a SupportExtrusionEntity),
    Owned(SupportExtrusionEntity),
}

impl SupportRef<'_> {
    fn entity(&self) -> &SupportExtrusionEntity {
        match self {
            Self::Borrowed(entity) => entity,
            Self::Owned(entity) => entity,
        }
    }
}

impl ChainEntity for SupportRef<'_> {
    fn first_point(&self) -> Point {
        self.entity().first_point()
    }

    fn last_point(&self) -> Point {
        self.entity().last_point()
    }

    fn can_reverse(&self) -> bool {
        self.entity().can_reverse()
    }

    fn reverse(&mut self) {
        let mut owned = self.entity().clone();
        owned.reverse();
        *self = Self::Owned(owned);
    }

    fn is_loop(&self) -> bool {
        self.entity().is_loop()
    }
}

fn selected_by_role(selected_role: ExtrusionRole, role: ExtrusionRole) -> bool {
    role == selected_role
        || (selected_role == ExtrusionRole::Mixed && role != ExtrusionRole::Ironing)
        || (matches!(
            selected_role,
            ExtrusionRole::Mixed | ExtrusionRole::SupportMaterialInterface
        ) && role == ExtrusionRole::Ironing)
}

pub(in crate::project_slice::gcode_emit) fn emit(
    output: &mut Vec<u8>,
    (entities, selected_role): (&[SupportExtrusionEntity], ExtrusionRole),
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    let short_paths = ShortPathSpeeds::new(&state.options, geometry.scale);
    // `GCode.cpp:9094-9101`: collect matching entities in stored order.
    let mut ordinary = Vec::new();
    let mut ironing = Vec::new();
    for entity in entities {
        let role = entity.role();
        if !selected_by_role(selected_role, role) {
            continue;
        }
        let reference = SupportRef::Borrowed(entity);
        if role == ExtrusionRole::Ironing {
            ironing.push(reference);
        } else {
            ordinary.push(reference);
        }
    }
    // `GCode.cpp:9107-9108`, `ShortestPath.cpp:1513-1528`: chain call-local
    // reversed clones; the shared support layer keeps its stored order and
    // orientations for every later instance or ironing call.
    for (group, selected_role) in [
        (ordinary.as_slice(), selected_role),
        (ironing.as_slice(), ExtrusionRole::Ironing),
    ] {
        // GCode::extrude_support (GCode.cpp:9060-9143) also scopes the
        // precision of the XY travels and retractions between paths.
        let previous = std::mem::replace(
            &mut state.force_standard_precision,
            selected_role != ExtrusionRole::Ironing,
        );
        let start = local_cursor(state, geometry);
        let result =
            chain_and_reorder_entities_const(group, start, geometry.scale).try_for_each(|entity| {
                emit_entity(
                    output,
                    entity.entity(),
                    (selected_role, short_paths),
                    geometry,
                    state,
                )
            });
        state.force_standard_precision = previous;
        result?;
    }
    Ok(())
}

fn emit_entity(
    output: &mut Vec<u8>,
    entity: &SupportExtrusionEntity,
    (selected_role, short_paths): (ExtrusionRole, ShortPathSpeeds),
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    match entity {
        SupportExtrusionEntity::Path(path) => {
            let speed = short_paths.select(path.role, || path_length(path));
            emit_path(output, path, geometry, state, (true, speed))?;
        }
        SupportExtrusionEntity::Loop(loop_) => {
            let speed = short_paths.select(loop_.role, || path_length(loop_));
            emit_loop(output, loop_, geometry, state, speed)?;
        }
        SupportExtrusionEntity::NoSort(entities) => {
            for entity in entities.iter().filter(|entity| {
                let role = entity.role();
                role == selected_role
                    || (selected_role == ExtrusionRole::Mixed && role != ExtrusionRole::Ironing)
            }) {
                emit_entity(
                    output,
                    entity,
                    (selected_role, short_paths),
                    geometry,
                    state,
                )?;
            }
        }
        SupportExtrusionEntity::MultiPath(paths) => {
            let speed = short_paths.select(entity.role(), || paths.iter().map(path_length).sum());
            if state.options.adaptive_pa.enabled {
                let mut weighted = 0.0;
                let mut total = 0.0;
                for path in paths {
                    let length = path_length(path) * geometry.scale.factor();
                    weighted += path.mm3_per_mm * length;
                    total += length;
                }
                state.adaptive_pa_flow = (total > 0.0).then(|| weighted / total);
                state.adaptive_pa_emitted = false;
            }
            for path in paths {
                emit_path(output, path, geometry, state, (false, speed))?;
                state.adaptive_pa_emitted = true;
            }
            state.adaptive_pa_flow = None;
            state.adaptive_pa_emitted = false;
            if state.options.wipe {
                let mut wipe = Vec::new();
                for path in paths {
                    let points = &path.polyline.points;
                    let first = (points[0].x, points[0].y);
                    let skip = usize::from(wipe.last().copied() == Some(first));
                    wipe.extend(points[skip..].iter().map(|point| (point.x, point.y)));
                }
                state.wipe_path = wipe
                    .into_iter()
                    .rev()
                    .map(|(x, y)| super::arc::Point {
                        x: geometry.scale.unscale(x),
                        y: geometry.scale.unscale(y),
                    })
                    .collect();
            }
        }
    }
    Ok(())
}

fn emit_path(
    output: &mut Vec<u8>,
    support: &SupportExtrusionPath,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
    (single_path, speed): (bool, Option<f64>),
) -> Result<(), crate::SliceError> {
    path::emit_with_speed(
        output,
        support
            .polyline
            .points
            .iter()
            .map(|point| (point.x, point.y)),
        (
            PathProperties {
                explicit_z: None,
                mm3_per_mm: support.mm3_per_mm,
                width: support.width,
                height: support.height,
                feature: feature(support.role),
                is_perimeter: false,
                is_support: true,
                end_clip: 0.0,
                fitting: &support.polyline.fitting,
                slope: None,
            },
            speed,
        ),
        geometry,
        state,
    )?;
    if !single_path
        || !state.options.wipe
        || !matches!(
            state.options.support_type,
            crate::ProcessSupportType::TreeAuto | crate::ProcessSupportType::TreeManual
        )
        || !matches!(
            support.role,
            ExtrusionRole::SupportMaterial
                | ExtrusionRole::SupportMaterialInterface
                | ExtrusionRole::SupportTransition
        )
    {
        return Ok(());
    }
    // GCode.cpp:6112-6123: Tree single paths keep a forward closest-end tail.
    state.wipe_path.reverse();
    let points = &support.polyline.points;
    let last = points.last().unwrap();
    let threshold = geometry.scale.scaled_delta(0.2);
    let dx = (points[0].x - last.x) as f64;
    let dy = (points[0].y - last.y) as f64;
    if (dx * dx + dy * dy).sqrt() <= threshold {
        return Ok(());
    }
    let mut minimum = threshold;
    let mut index = points.len();
    for (i, point) in points.iter().enumerate() {
        let dx = (point.x - last.x) as f64;
        let dy = (point.y - last.y) as f64;
        let dz = (point.z - last.z) as f64;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if dist < minimum {
            minimum = dist;
        }
        if minimum < threshold && dist > minimum {
            index = i;
            break;
        }
    }
    state.wipe_path.drain(..index - 1);
    Ok(())
}

fn emit_loop(
    output: &mut Vec<u8>,
    support: &SupportExtrusionPath,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
    speed: Option<f64>,
) -> Result<(), crate::SliceError> {
    let polyline = support.loop_polyline(
        local_cursor(state, geometry),
        geometry.scale,
        state.spiral_vase.then_some(state.options.wall_direction),
    );
    let end_clip = if state.spiral_vase_layer {
        0.0
    } else {
        state.options.seam_gap
    };
    let length = polyline
        .points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x - pair[0].x) as f64;
            let dy = (pair[1].y - pair[0].y) as f64;
            (dx * dx + dy * dy).sqrt()
        })
        .sum::<f64>();
    if end_clip > 0.0 && length <= end_clip / geometry.scale.factor() {
        return Ok(());
    }
    path::emit_with_speed(
        output,
        polyline.points.iter().map(|point| (point.x, point.y)),
        (
            PathProperties {
                explicit_z: None,
                mm3_per_mm: support.mm3_per_mm,
                width: support.width,
                height: support.height,
                feature: feature(support.role),
                is_perimeter: false,
                is_support: true,
                end_clip,
                fitting: &polyline.fitting,
                slope: None,
            },
            speed,
        ),
        geometry,
        state,
    )?;
    if state.options.wipe {
        state.wipe_path.reverse();
    }
    Ok(())
}

// GCode.cpp::extrude_support selects one speed per complete extrusion entity.
#[derive(Clone, Copy)]
struct ShortPathSpeeds {
    length_limit: f64,
    support: f64,
    interface: f64,
}

impl ShortPathSpeeds {
    fn new(options: &super::MotionOptions, scale: CoordinateScale) -> Self {
        let threshold = options.small_support_perimeter_threshold;
        let configured = options.small_support_perimeter_speed;
        let resolve = |base| match configured {
            FloatOrPercent::Float(0.0) | FloatOrPercent::Percent(crate::Percent(0.0)) => base * 0.5,
            FloatOrPercent::Float(value) => value,
            FloatOrPercent::Percent(value) => base * value.0 / 100.0,
        };
        Self {
            length_limit: scale.scaled_delta(threshold) * 2.0 * std::f64::consts::PI,
            support: resolve(options.support_speed),
            interface: resolve(options.support_interface_speed),
        }
    }

    fn select(self, role: ExtrusionRole, length: impl FnOnce() -> f64) -> Option<f64> {
        let speed = match role {
            ExtrusionRole::SupportMaterial | ExtrusionRole::SupportTransition => self.support,
            ExtrusionRole::SupportMaterialInterface => self.interface,
            _ => return None,
        };
        if length() > self.length_limit {
            return None;
        }
        (speed > 0.0).then_some(speed)
    }
}

// ExtrusionEntity.cpp::length uses the scaled XYZ point sequence.
fn path_length(path: &SupportExtrusionPath) -> f64 {
    path.polyline
        .points
        .windows(2)
        .map(|pair| {
            let dx = (pair[1].x - pair[0].x) as f64;
            let dy = (pair[1].y - pair[0].y) as f64;
            let dz = (pair[1].z - pair[0].z) as f64;
            (dx * dx + dy * dy + dz * dz).sqrt()
        })
        .sum()
}

fn feature(role: ExtrusionRole) -> &'static str {
    match role {
        ExtrusionRole::SupportMaterial => "Support",
        ExtrusionRole::SupportMaterialInterface => "Support interface",
        ExtrusionRole::SupportTransition => "Support transition",
        ExtrusionRole::Ironing => "Ironing",
        _ => unreachable!("support generator emits only support and ironing roles"),
    }
}
