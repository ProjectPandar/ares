//! Native full-object / full-instance selection classification for the
//! window STL export rows (`Selection.cpp:2317-2478`).

use crate::Project;

use super::WindowStlTarget;

pub(super) enum Selection {
    SingleFullObject { object: usize },
    MultipleFullObject(Vec<(usize, usize)>),
    Refused,
}

pub(super) fn classify(project: &Project, targets: &[WindowStlTarget]) -> Selection {
    if targets.is_empty() {
        return Selection::Refused;
    }
    let mut chosen: std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>> =
        Default::default();
    for target in targets {
        if target.volume.is_some() {
            return Selection::Refused;
        }
        let Some(object_index) = project
            .objects()
            .iter()
            .position(|object| object.id() == target.object)
        else {
            return Selection::Refused;
        };
        let object = &project.objects()[object_index];
        let instances = chosen.entry(object_index).or_default();
        match target.instance {
            Some(index) if index < object.instances().len() => {
                instances.insert(index);
            }
            Some(_) => return Selection::Refused,
            None => instances.extend(0..object.instances().len()),
        }
    }
    if chosen.len() == 1 {
        let (&object_index, ours) = chosen.iter().next().unwrap();
        let object = &project.objects()[object_index];
        if ours.len() == object.instances().len() {
            return Selection::SingleFullObject {
                object: object_index,
            };
        }
        return Selection::Refused;
    }
    if chosen.iter().all(|(&object_index, ours)| {
        let object = &project.objects()[object_index];
        ours.len() == object.instances().len()
    }) {
        let mut pairs = Vec::new();
        for (object, instances) in chosen {
            for instance in instances {
                pairs.push((object, instance));
            }
        }
        return Selection::MultipleFullObject(pairs);
    }
    Selection::Refused
}

/// `Selection::get_object_idx` (`Selection.cpp:966-969`): the sole selected
/// object index, or `None` when the selection spans zero or several objects.
pub(super) fn single_selected_object(
    project: &Project,
    targets: &[WindowStlTarget],
) -> Option<usize> {
    let mut selected = None;
    for target in targets {
        let index = project
            .objects()
            .iter()
            .position(|object| object.id() == target.object)?;
        if let Some(previous) = selected {
            if previous != index {
                return None;
            }
        } else {
            selected = Some(index);
        }
    }
    selected
}
