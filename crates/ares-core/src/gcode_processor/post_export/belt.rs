//! Belt preview checks (`GCodeViewer.cpp:1424-1518,1633-1688`):
//! designed-view back-transform, min-corner anchor, extrusion box and
//! `m_belt_layer_zs`.

use crate::gcode_processor::{ChunkedMoves, EMoveType, GCodeProcessorResult, MoveVertex};
use crate::project::Transform3d;
use crate::{ExtrusionRole, Point3d, Project, ProjectSettings};

use super::layers::{transform_position_f32, viewer_layers};

pub(super) struct BeltAnalysis {
    pub(super) last_layer_z: Option<f64>,
    pub(super) contained: bool,
    pub(super) transform: Option<Transform3d>,
}

const ANCHOR_CLIP_MARGIN_MM: f64 = 10.0;
const ANCHOR_CLIP_MIN_KEEP: f64 = 0.5;

pub(super) fn analyze(
    result: &GCodeProcessorResult,
    project: &Project,
    settings: &ProjectSettings,
    model_bbox: Option<([f64; 3], [f64; 3])>,
) -> Option<BeltAnalysis> {
    let printer = &settings.printer.remaining;
    if !(printer.belt_printer.0 && result.belt_tilt_angle > 0.0) {
        return None;
    }
    let mut belt_inv =
        crate::project_slice::belt::back_transform::build_gcode_back_transform(printer);
    if result.belt_z_origin != 0.0 {
        belt_inv = belt_inv.translated(Point3d::new(0.0, 0.0, -f64::from(result.belt_z_origin)));
    }
    let apply_belt = !crate::project_slice::belt::back_transform::is_approx_identity(belt_inv);
    if apply_belt
        && let Some(model_bbox) = model_bbox
        && let Some(tp) = anchor_bbox(&result.moves, belt_inv, model_bbox)
    {
        let d = [
            model_bbox.0[0] - tp.0[0],
            model_bbox.0[1] - tp.0[1],
            model_bbox.0[2] - tp.0[2],
        ];
        belt_inv = belt_inv.pretranslated(Point3d::new(d[0], d[1], d[2]));
    }
    let transform = apply_belt.then_some(belt_inv);
    let (layers_count, viewer_z) = viewer_layers(&result.moves, transform);
    let mut belt_layer_zs = Vec::new();
    let mut source_layer = u32::MAX;
    for mv in result.moves.iter().skip(1) {
        if mv.layer_id != source_layer {
            source_layer = mv.layer_id;
            belt_layer_zs.push(f64::from(mv.print_z));
        }
    }
    let last_layer_z = if belt_layer_zs.len() == layers_count && !belt_layer_zs.is_empty() {
        belt_layer_zs.last().copied()
    } else {
        viewer_z
    };
    let contained = extrusion_bbox_inside(&result.moves, transform, bed_bbox(project, settings));
    Some(BeltAnalysis {
        last_layer_z,
        contained,
        transform,
    })
}

struct AnchorBounds {
    full: Option<([f64; 3], [f64; 3])>,
    clip: Option<([f64; 3], [f64; 3])>,
    n_filtered: usize,
    n_clip: usize,
}

fn anchor_bbox(
    moves: &ChunkedMoves,
    belt_inv: Transform3d,
    model_bbox: ([f64; 3], [f64; 3]),
) -> Option<([f64; 3], [f64; 3])> {
    let y_lo = model_bbox.0[1] - ANCHOR_CLIP_MARGIN_MM;
    let y_hi = model_bbox.1[1] + ANCHOR_CLIP_MARGIN_MM;
    let mut bounds = accumulate_anchor(moves, belt_inv, (y_lo, y_hi), true);
    if bounds.n_filtered == 0 {
        bounds = accumulate_anchor(moves, belt_inv, (y_lo, y_hi), false);
    }
    if bounds.clip.is_some()
        && bounds.n_filtered > 0
        && bounds.n_clip as f64 >= ANCHOR_CLIP_MIN_KEEP * bounds.n_filtered as f64
    {
        bounds.clip
    } else {
        bounds.full
    }
}

fn accumulate_anchor(
    moves: &ChunkedMoves,
    belt_inv: Transform3d,
    (y_lo, y_hi): (f64, f64),
    body_only: bool,
) -> AnchorBounds {
    let mut full: Option<([f64; 3], [f64; 3])> = None;
    let mut clip: Option<([f64; 3], [f64; 3])> = None;
    let mut n_filtered = 0usize;
    let mut n_clip = 0usize;
    for mv in moves.iter() {
        if mv.move_type != EMoveType::Extrude
            || mv.layer_id < 1
            || (body_only && !is_object_body(mv.extrusion_role))
        {
            continue;
        }
        n_filtered += 1;
        let p = transform_position_f64(belt_inv, mv.position);
        merge(&mut full, p);
        if (y_lo..=y_hi).contains(&p[1]) {
            merge(&mut clip, p);
            n_clip += 1;
        }
    }
    AnchorBounds {
        full,
        clip,
        n_filtered,
        n_clip,
    }
}

fn is_object_body(role: ExtrusionRole) -> bool {
    !matches!(
        role,
        ExtrusionRole::SupportMaterial
            | ExtrusionRole::SupportMaterialInterface
            | ExtrusionRole::SupportTransition
            | ExtrusionRole::Skirt
            | ExtrusionRole::Brim
            | ExtrusionRole::WipeTower
    )
}

fn bed_bbox(project: &Project, settings: &ProjectSettings) -> Option<([f64; 3], [f64; 3])> {
    let (origin_x, origin_y) = project.plate_origin();
    let area = &settings.printer.remaining.printable_area.0;
    if area.is_empty() {
        return None;
    }
    let min_x = area
        .iter()
        .map(|p| p.x + origin_x)
        .fold(f64::INFINITY, f64::min);
    let max_x = area
        .iter()
        .map(|p| p.x + origin_x)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = area
        .iter()
        .map(|p| p.y + origin_y)
        .fold(f64::INFINITY, f64::min);
    let max_y = area
        .iter()
        .map(|p| p.y + origin_y)
        .fold(f64::NEG_INFINITY, f64::max);
    let height = settings.printer.remaining.printable_height.0;
    Some((
        [min_x - 1.0, min_y - 1.0, -1.0],
        [max_x + 1.0, max_y + 1.0, height + 1.0],
    ))
}

fn extrusion_bbox_inside(
    moves: &ChunkedMoves,
    transform: Option<Transform3d>,
    bed: Option<([f64; 3], [f64; 3])>,
) -> bool {
    let mut bbox: Option<([f32; 3], [f32; 3])> = None;
    let mut previous: Option<&MoveVertex> = None;
    let mut move_id = 0usize;
    for current in moves.iter() {
        let prev = previous.replace(current);
        move_id += 1;
        let Some(prev) = prev else {
            continue;
        };
        let is_extrusion = current.move_type == EMoveType::Extrude
            && !matches!(
                current.extrusion_role,
                ExtrusionRole::None | ExtrusionRole::Custom
            );
        if !is_extrusion {
            continue;
        }
        let position =
            |source: [f32; 3]| transform.map_or(source, |t| transform_position_f32(t, source));
        if starts_path(prev, current, move_id == 2) {
            merge_f32(&mut bbox, position(prev.position));
        }
        merge_f32(&mut bbox, position(current.position));
    }
    let Some((min, max)) = bbox else {
        return true;
    };
    let Some((bed_min, bed_max)) = bed else {
        return true;
    };
    (0..3)
        .all(|axis| f64::from(min[axis]) >= bed_min[axis] && f64::from(max[axis]) <= bed_max[axis])
}

fn starts_path(prev: &MoveVertex, curr: &MoveVertex, first: bool) -> bool {
    matches!(
        curr.move_type,
        EMoveType::Noop | EMoveType::Extrude | EMoveType::Travel | EMoveType::Wipe
    ) && (first
        || prev.move_type != curr.move_type
        || prev.extrusion_role != curr.extrusion_role
        || prev.mm3_per_mm != curr.mm3_per_mm
        || prev.acceleration != curr.acceleration
        || prev.jerk != curr.jerk)
}

fn transform_position_f64(transform: Transform3d, position: [f32; 3]) -> [f64; 3] {
    let m = transform.as_matrix();
    let [x, y, z] = position.map(f64::from);
    [
        m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3],
        m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3],
        m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3],
    ]
}

fn merge(bbox: &mut Option<([f64; 3], [f64; 3])>, point: [f64; 3]) {
    match bbox {
        Some((min, max)) => {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        None => *bbox = Some((point, point)),
    }
}

fn merge_f32(bbox: &mut Option<([f32; 3], [f32; 3])>, point: [f32; 3]) {
    match bbox {
        Some((min, max)) => {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        None => *bbox = Some((point, point)),
    }
}
