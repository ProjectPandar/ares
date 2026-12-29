//! `GCodeProcessor::add_object_mass` (`GCodeProcessor.cpp:7860-7916`).

use super::MoveRecorder;
use crate::ExtrusionRole;
use crate::gcode_processor::{MassBox, ObjectMass, ObjectMassSum};

const DEFAULT_FILAMENT_DENSITY: f32 = 1.245;

fn support(role: ExtrusionRole) -> bool {
    matches!(
        role,
        ExtrusionRole::SupportMaterial
            | ExtrusionRole::SupportMaterialInterface
            | ExtrusionRole::SupportTransition
    )
}

fn multiply(linear: [[f64; 3]; 3], vector: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        (linear[row][0] * vector[0] + linear[row][1] * vector[1]) + linear[row][2] * vector[2]
    })
}

fn merge_add(
    masses: &mut Vec<ObjectMass>,
    index: i32,
    sum: &ObjectMassSum,
    extent: &MassBox,
    belt_extent: &MassBox,
    layer: usize,
) {
    if index < 0 {
        return;
    }
    let index = index as usize;
    if masses.len() <= index {
        masses.resize(index + 1, ObjectMass::default());
    }
    masses[index].add(sum, extent, belt_extent, layer);
}

impl MoveRecorder<'_> {
    pub(super) fn add_mass(&mut self, start: [f64; 4], end: [f64; 4], volume: f32) {
        let role = self.role;
        if volume <= 0.0
            || matches!(
                role,
                ExtrusionRole::None
                    | ExtrusionRole::Skirt
                    | ExtrusionRole::WipeTower
                    | ExtrusionRole::Custom
                    | ExtrusionRole::Mixed
            )
        {
            return;
        }
        let density = self
            .filament_densities
            .get(self.filament)
            .map(|density| density.0 as f32)
            .filter(|&density| density > 0.0)
            .unwrap_or(DEFAULT_FILAMENT_DENSITY);
        let mass = f64::from(volume) * f64::from(density);
        let half_height = 0.5 * f64::from(self.height);
        let extruder_offset = self
            .extruder_offsets
            .get(self.filament)
            .copied()
            .unwrap_or_default();
        let offset = [
            self.x_offset + f64::from(extruder_offset[0]),
            self.y_offset + f64::from(extruder_offset[1]),
            f64::from(-self.z_offset) - half_height,
        ];
        let start = [
            start[0] + offset[0],
            start[1] + offset[1],
            start[2] + offset[2],
        ];
        let end = [end[0] + offset[0], end[1] + offset[1], end[2] + offset[2]];
        let midpoint = [
            0.5 * (start[0] + end[0]),
            0.5 * (start[1] + end[1]),
            0.5 * (start[2] + end[2]),
        ];
        let lhs = |v: [f64; 3]| [v[0], v[0], v[1]];
        let rhs = |v: [f64; 3]| [v[1], v[2], v[2]];
        let (ls, le, rs, re) = (lhs(start), lhs(end), rhs(start), rhs(end));
        let moment = std::array::from_fn(|axis| 0.5 * mass * (start[axis] + end[axis]));
        let second = std::array::from_fn(|axis| {
            mass / 3.0
                * ((start[axis] * start[axis] + start[axis] * end[axis]) + end[axis] * end[axis])
        });
        let cross = std::array::from_fn(|axis| {
            mass / 6.0
                * (((2.0 * (ls[axis] * rs[axis]) + ls[axis] * re[axis]) + le[axis] * rs[axis])
                    + 2.0 * (le[axis] * re[axis]))
        });
        let sum = ObjectMassSum {
            mass,
            volume: f64::from(volume),
            moment,
            second,
            cross,
        };
        let mut extent = MassBox::default();
        let low = [
            start[0].min(end[0]),
            start[1].min(end[1]),
            start[2].min(end[2]) - half_height,
        ];
        let high = [
            start[0].max(end[0]),
            start[1].max(end[1]),
            start[2].max(end[2]) + half_height,
        ];
        extent.merge_point(low);
        extent.merge_point(high);
        let mut belt_extent = MassBox::default();
        if let Some(linear) = self.belt_linear {
            let belt_start = multiply(linear, start);
            let belt_end = multiply(linear, end);
            let belt_half = multiply(linear, [0.0, 0.0, half_height]).map(f64::abs);
            let low =
                std::array::from_fn(|axis| belt_start[axis].min(belt_end[axis]) - belt_half[axis]);
            let high =
                std::array::from_fn(|axis| belt_start[axis].max(belt_end[axis]) + belt_half[axis]);
            belt_extent.merge_point(low);
            belt_extent.merge_point(high);
        }
        let part = role != ExtrusionRole::Brim && !support(role);
        let layer = self.layer_id.max(1) - 1;
        self.plate_mass
            .add(&sum, &extent, &belt_extent, layer as usize);
        if role == ExtrusionRole::Brim || self.mass_locator.is_none() {
            return;
        }
        let locator = self.mass_locator.as_ref().expect("checked above");
        let location = locator.locate(
            [midpoint[0], midpoint[1], midpoint[2] + half_height],
            !part,
            &mut self.mass_last,
        );
        if part {
            merge_add(
                &mut self.masses,
                location.object,
                &sum,
                &extent,
                &belt_extent,
                layer as usize,
            );
            merge_add(
                &mut self.body_masses,
                location.body,
                &sum,
                &extent,
                &belt_extent,
                layer as usize,
            );
        } else {
            merge_add(
                &mut self.support_masses,
                location.object,
                &sum,
                &extent,
                &belt_extent,
                layer as usize,
            );
        }
    }
}
