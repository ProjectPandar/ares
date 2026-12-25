use std::collections::BTreeMap;

use super::super::Project;
use crate::Point3d;
use crate::project::CliPlatePlacement;

pub(super) fn translate_saved_plates(
    project: &mut Project,
    shifts: impl Iterator<Item = [f64; 2]>,
) {
    project.cli_plate_placement = CliPlatePlacement::Translated;
    let offsets: BTreeMap<_, _> = project
        .plates
        .iter()
        .zip(shifts)
        .flat_map(|(plate, [x, y])| {
            let shift = Point3d::new(x, y, 0.0);
            plate
                .instances()
                .iter()
                .copied()
                .map(move |identity| ((identity[0], identity[1]), shift))
        })
        .collect();
    let instances = project.objects.iter_mut().flat_map(|object| {
        object
            .instances
            .iter_mut()
            .chain(&mut object.import_instances)
    });
    for instance in instances {
        if let Some(&shift) = offsets.get(&(instance.object_id(), instance.instance_id())) {
            instance.transform = instance.transform.pretranslated(shift);
        }
    }
}
