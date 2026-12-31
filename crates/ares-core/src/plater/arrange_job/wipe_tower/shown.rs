//! The prime tower the arrange scene shows for a plate (`GLCanvas3D::WipeTowerInfo`,
//! `GLCanvas3D.cpp:6149-6185`; `load_wipe_tower_preview`, `3DScene.cpp:987-1052`).

use super::EPSILON;
use crate::arrangement::ArrangePolygon;
use crate::geometry::{ExPolygon, JoinType, Point, Polygon, offset_paths};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::project_slice::gcode_emit::wipe_tower_estimate::{
    first_layer_outline, resolve_wipe_tower_type,
};

/// `GLCanvas3D::WipeTowerInfo` of a plate's tower volume: its box with the brim and the
/// position clamped onto the plate.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShownTower {
    pub(super) bb: ([f64; 2], [f64; 2]),
    pub(super) pos: [f64; 2],
}

impl ShownTower {
    /// `WipeTower::get_arrange_polygon` through `get_wipetower_arrange_poly`: a fixed virtual
    /// item on bed 0 with a raised priority.
    pub(crate) fn arrange_polygon(&self) -> ArrangePolygon {
        let scaled = |value: f64| (value / 1e-6) as i64;
        let (min, max) = self.bb;
        let contour = Polygon::new(vec![
            Point::new(scaled(min[0]), scaled(min[1])),
            Point::new(scaled(max[0]), scaled(min[1])),
            Point::new(scaled(max[0]), scaled(max[1])),
            Point::new(scaled(min[0]), scaled(max[1])),
        ]);
        ArrangePolygon {
            poly: ExPolygon::new(contour, Vec::new()),
            translation: Point::new(scaled(self.pos[0]), scaled(self.pos[1])),
            name: "WipeTower".to_owned(),
            is_virt_object: true,
            is_wipe_tower: true,
            priority: 1,
            bed_idx: 0,
            ..ArrangePolygon::default()
        }
    }
}

/// First-layer brim outline grown by the brim width, or the outline when the offset is empty;
/// `None` under the scaled `EPSILON` area test (`its_make_rib_brim`).
pub(in crate::plater) fn brim_slab(
    config: &DynamicPrintConfig,
    (width, depth, height): (f32, f32, f32),
    brim: f32,
    is_bbl: bool,
) -> Option<Polygon> {
    if brim <= 0.0 {
        return None;
    }
    let outline = first_layer_outline(
        config,
        resolve_wipe_tower_type(config, is_bbl),
        (f64::from(width), f64::from(depth), f64::from(height)),
    );
    let delta = (brim / 1e-6_f32) as i64 as f32;
    let grown = offset_paths(std::slice::from_ref(&outline), delta, JoinType::Miter, 3.0)
        .expect("brim outline");
    let slab = grown.first().unwrap_or(&outline);
    (slab.area() >= (EPSILON / 1e-6).trunc()).then(|| slab.clone())
}

/// The 2D box of `load_wipe_tower_preview`'s shell, its height last. `None` where no volume loads.
pub(super) fn preview_box(
    config: &DynamicPrintConfig,
    (width, depth, height): (f32, f32, f32),
    brim: f32,
    is_bbl: bool,
) -> Option<([f32; 2], [f32; 2], f32)> {
    if depth < 0.01 {
        return None;
    }
    let height = if height == 0.0 { 0.1 } else { height };
    let slab = brim_slab(config, (width, depth, height), brim, is_bbl);
    let (min, max) = shell_box([width, depth], slab.as_ref());
    let top = if slab.is_some() {
        height.max(0.2)
    } else {
        height
    };
    Some((min, max, top))
}

/// The box of the tower's body and its brim slab, in tower coordinates.
pub(in crate::plater) fn shell_box(size: [f32; 2], slab: Option<&Polygon>) -> ([f32; 2], [f32; 2]) {
    let (mut min, mut max) = ([0.0_f32; 2], size);
    for point in slab.into_iter().flat_map(Polygon::points) {
        let (x, y) = (point.x() as f32 * 1e-6_f32, point.y() as f32 * 1e-6_f32);
        min = [min[0].min(x), min[1].min(y)];
        max = [max[0].max(x), max[1].max(y)];
    }
    (min, max)
}
