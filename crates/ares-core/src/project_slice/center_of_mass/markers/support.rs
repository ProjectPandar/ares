use super::super::MassProperties;
use super::super::mass_properties::center_outer;
use crate::ProjectObject;
use crate::gcode_processor::ObjectMassSum;

pub(super) const DEFAULT_FILAMENT_DENSITY: f64 = 1.245_f32 as f64;

pub(super) fn volume_density(
    volume: &crate::ProjectVolume,
    object: &ProjectObject,
    densities: &[f64],
) -> f64 {
    let filament = volume.effective_filament(object).max(1) as usize;
    let density = densities
        .get(filament.saturating_sub(1))
        .copied()
        .unwrap_or(0.0);
    if density > 0.0 {
        density
    } else {
        DEFAULT_FILAMENT_DENSITY
    }
}

pub(super) fn mass_sum(mass: &MassProperties) -> ObjectMassSum {
    let center = mass.center;
    let outer = center_outer(center);
    let mut sum = ObjectMassSum {
        mass: mass.mass,
        volume: mass.volume,
        moment: [
            mass.mass * center[0],
            mass.mass * center[1],
            mass.mass * center[2],
        ],
        ..Default::default()
    };
    let second = std::array::from_fn(|row| {
        std::array::from_fn(|column| mass.mass * (mass.spread[row][column] + outer[row][column]))
    });
    sum.set_second_moments(second);
    sum
}
