use super::super::MassProperties;
use super::super::mass_properties::center_outer;
use super::DEFAULT_FILAMENT_DENSITY;
use crate::gcode_processor::ObjectMassSum;
use crate::{OrcaFloat, Project, ProjectInstance, ProjectObject};

pub(super) fn volume_density(
    volume: &crate::ProjectVolume,
    object: &ProjectObject,
    densities: &[OrcaFloat],
) -> f64 {
    let filament = volume.effective_filament(object).max(1) as usize;
    let density = densities
        .get(filament.saturating_sub(1))
        .map_or(0.0, |density| density.0);
    if density > 0.0 {
        density
    } else {
        DEFAULT_FILAMENT_DENSITY
    }
}

pub(super) fn plate_index(
    project: &Project,
    object: &ProjectObject,
    instance: &ProjectInstance,
) -> Option<usize> {
    project.plates().iter().position(|plate| {
        plate
            .instances()
            .iter()
            .any(|record| record[0] == object.id() && record[1] == instance.instance_id())
    })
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
