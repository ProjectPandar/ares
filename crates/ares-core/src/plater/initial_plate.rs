use crate::Project;

use super::session::{Model, PlaterSession, SessionInput};

pub(crate) fn initialize_slice_plates(mut project: Project) -> Project {
    if !project.plates().is_empty() {
        // PartPlate.cpp:8562-8693: loaded plates without <model_instance> entries
        // still run reload_all_objects() so plate bounds and tower fitting see them.
        if project
            .plates()
            .iter()
            .all(|plate| plate.instances().is_empty())
        {
            return reload_slice_plate_membership(project);
        }
        return project;
    }
    // PartPlateList::init creates plate 1 before reload_all_objects assigns membership.
    project.initialize_plate(Vec::new());
    let mut session = PlaterSession::with_project(Vec::new(), project);
    session
        .plates
        .reload_all_objects(&Model(&mut session.project));
    let instances = session.plates.plates[0]
        .instances
        .iter()
        .map(|&(object, instance)| {
            let instance = &session.project.objects()[object].instances()[instance];
            [
                instance.object_id(),
                instance.instance_id(),
                instance.labeled_id(),
            ]
        })
        .collect();
    session.project.initialize_plate(instances);
    session.project
}

/// `PartPlateList::reload_all_objects` (`PartPlate.cpp:7490-7534`) for the
/// existing plate grid, preserving each plate's record and id.
pub(crate) fn reload_slice_plate_membership(project: Project) -> Project {
    if project.plates().is_empty() {
        return initialize_slice_plates(project);
    }
    reload_membership(PlaterSession::with_project(Vec::new(), project))
}

/// `PartPlateList::reload_all_objects` with an explicit plate grid and height.
pub(crate) fn reload_plate_membership_with_grid(
    project: Project,
    size: (i32, i32),
    height: i32,
) -> Project {
    if project.plates().is_empty() {
        return initialize_slice_plates(project);
    }
    reload_membership(PlaterSession::from_source_with_grid(
        SessionInput::Bytes(Vec::new()),
        project,
        size,
        height,
    ))
}

fn reload_membership(mut session: PlaterSession) -> Project {
    session
        .plates
        .reload_all_objects(&Model(&mut session.project));
    let plates = session
        .plates
        .plates
        .iter()
        .map(|plate| {
            plate
                .instances
                .iter()
                .map(|&(object, instance)| {
                    let placed = &session.project.objects()[object].instances()[instance];
                    [
                        placed.object_id(),
                        placed.instance_id(),
                        placed
                            .saved_identify_id()
                            .unwrap_or_else(|| placed.labeled_id()),
                    ]
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    for (index, instances) in plates.into_iter().enumerate() {
        session.project.replace_plate_instances(index, instances);
    }
    session.project
}
