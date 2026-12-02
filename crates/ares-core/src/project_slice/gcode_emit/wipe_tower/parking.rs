//! `WipeTower2::toolchange_Change` tower-side clearance (`WipeTower2.cpp:1758–1827`).
use super::{
    estimate::auto_brim_by_height,
    generator::Generator,
    geometry::{BoxCoordinates, cone_base, new_scale, unscaled},
    postprocess::transform,
    writer::Writer,
};
use crate::{
    ProcessWipeTowerWallType,
    geometry::{BoundingBox, ClipperError},
};

impl Generator<'_> {
    pub(super) fn thermal_park(&self, writer: &Writer) -> Result<Option<[f32; 2]>, ClipperError> {
        let (min, max) = self.parking_envelope()?;
        let [x, y] = writer.position;
        let (near, far, direction) = if x < self.plan.width / 2.0 {
            (min, max, -1.0)
        } else {
            (max, min, 1.0)
        };
        let angle = (self.settings.process.print.wipe_tower_rotation_angle.0 as f32 as f64)
            .to_radians() as f32;
        let rotated = |x| writer.rotated([x, y]);
        let on_bed = |x| {
            let [x, y] = rotated(x);
            let point = transform(
                [x + self.rib_offset[0], y + self.rib_offset[1]],
                self.position,
                angle,
            );
            self.bed.contains(&new_scale(point, self.scale))
        };
        let near_stop = near + direction * 2.0;
        if on_bed(near_stop) {
            return Ok(Some(rotated(near_stop)));
        }
        let mut on = near + direction * 0.5;
        if !on_bed(on) {
            let far_stop = far - direction * 2.0;
            return Ok(on_bed(far_stop).then(|| rotated(far_stop)));
        }
        let mut off = near_stop;
        for _ in 0..8 {
            let middle = 0.5 * (on + off);
            if on_bed(middle) {
                on = middle;
            } else {
                off = middle;
            }
        }
        Ok(Some(rotated(on)))
    }

    fn parking_envelope(&self) -> Result<(f32, f32), ClipperError> {
        let layer = &self.plan.layers[self.layer_index];
        let print = &self.settings.process.print;
        let width = self.plan.width;
        let wall_depth = layer.depth + self.plan.perimeter_width;
        let (mut min, mut max) = (0.0_f32, width);
        match print.wipe_tower_wall_type {
            ProcessWipeTowerWallType::Rib => {
                let wall = self.shape().rib_polygon(
                    BoxCoordinates::new([0.0; 2], [width, wall_depth]),
                    self.scale,
                )?;
                let bounds = BoundingBox::from_polygon(&wall).expect("the rib wall has points");
                min = min.min(unscaled(bounds.min(), self.scale)[0]);
                max = max.max(unscaled(bounds.max(), self.scale)[0]);
            }
            ProcessWipeTowerWallType::Cone => {
                let height = f64::from(self.plan.height);
                let angle = f64::from(print.wipe_tower_cone_angle.0 as f32);
                let (_, stretch) =
                    cone_base(f64::from(width), height, f64::from(self.plan.depth), angle);
                let z = if self.plan.no_sparse {
                    self.current_height + layer.height
                } else {
                    layer.z
                };
                let radius = (angle / 2.0).to_radians().tan() * (height - f64::from(z));
                let half_depth = f64::from(wall_depth) / 2.0;
                if radius > half_depth + 0.01 {
                    let bulge =
                        ((radius * radius - half_depth * half_depth).sqrt() / stretch) as f32;
                    min = min.min(width / 2.0 - bulge);
                    max = max.max(width / 2.0 + bulge);
                }
            }
            ProcessWipeTowerWallType::Rectangle => {}
        }
        if self.is_first_layer() {
            let mut brim = print.prime_tower_brim_width.0 as f32;
            if brim < 0.0 {
                brim = auto_brim_by_height(self.plan.height);
            }
            min -= brim;
            max += brim;
        }
        Ok((min, max))
    }
}
