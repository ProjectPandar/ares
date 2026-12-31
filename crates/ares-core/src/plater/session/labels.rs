//! Window-only instance labels: the GUI gives every loaded instance a runtime
//! label, so a project that repeats a saved `identify_id` still has distinct
//! labels and saved ids (`Model.hpp:1433-1448`, `bbs_3mf.cpp:8610-8613,8859-8862`).

use std::collections::{BTreeMap, BTreeSet};

use crate::Project;

/// Keeps the first use of each number and gives a repeated instance a number
/// no other instance of the project has, in object and instance order.
pub(in crate::plater) fn unique_instance_labels(project: &mut Project) {
    let mut used = BTreeSet::new();
    let mut next = project
        .objects()
        .iter()
        .flat_map(|object| object.instances())
        .flat_map(|instance| [instance.identify_id(), instance.labeled_id()])
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut rewrites = BTreeMap::new();
    for object in project.objects() {
        for instance in object.instances() {
            let current = instance.identify_id();
            if used.insert(current) {
                continue;
            }
            while !used.insert(next) {
                next = next.saturating_add(1);
            }
            rewrites.insert((object.id(), instance.instance_id()), next);
            next = next.saturating_add(1);
        }
    }
    if rewrites.is_empty() {
        return;
    }
    for object in project.objects_mut() {
        let object_id = object.id();
        for instance in object
            .instances
            .iter_mut()
            .chain(&mut object.import_instances)
        {
            if let Some(&fresh) = rewrites.get(&(object_id, instance.instance_id())) {
                instance.set_unique_label(fresh);
            }
        }
    }
    let plates: Vec<(usize, Vec<[u32; 3]>)> = project
        .plates()
        .iter()
        .enumerate()
        .filter_map(|(index, plate)| {
            let mut instances = plate.instances().to_vec();
            let mut changed = false;
            for entry in &mut instances {
                if let Some(&fresh) = rewrites.get(&(entry[0], entry[1])) {
                    entry[2] = fresh;
                    changed = true;
                }
            }
            changed.then_some((index, instances))
        })
        .collect();
    for (index, instances) in plates {
        project.replace_plate_instances(index, instances);
    }
}
