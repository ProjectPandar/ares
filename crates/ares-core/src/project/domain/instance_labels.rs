//! Window-only instance labels: the GUI gives every loaded instance a runtime
//! label, so a project that repeats a saved `identify_id` still has distinct
//! labels and saved ids (`Model.hpp:1433-1448`, `bbs_3mf.cpp:8610-8613,8859-8862`).

use std::collections::{BTreeMap, BTreeSet};

use super::{Project, ProjectInstance};

fn fresh_label(used: &mut BTreeSet<u32>, next: &mut u32, current: u32) -> Option<u32> {
    if used.insert(current) {
        return None;
    }
    let fresh = *next;
    *next += 1;
    Some(fresh)
}

fn apply_label(
    instance: &mut ProjectInstance,
    object_id: u32,
    rewrites: &BTreeMap<(u32, u32), u32>,
) {
    if let Some(&fresh) = rewrites.get(&(object_id, instance.instance_id())) {
        instance.set_unique_label(fresh);
    }
}

fn apply_plate_label(entry: &mut [u32; 3], rewrites: &BTreeMap<(u32, u32), u32>) {
    if let Some(&fresh) = rewrites.get(&(entry[0], entry[1])) {
        entry[2] = fresh;
    }
}

impl Project {
    /// Keeps the first use of each number and gives a repeated instance a number
    /// no other instance of the project has, in object and instance order.
    pub(crate) fn make_instance_labels_unique(&mut self) {
        let mut used = BTreeSet::new();
        let mut next = self
            .objects
            .iter()
            .flat_map(|object| object.instances())
            .flat_map(|instance| [instance.identify_id(), instance.labeled_id()])
            .max()
            .unwrap_or(0)
            + 1;
        let mut rewrites = BTreeMap::new();
        for (object, instance) in self.objects.iter().flat_map(|object| {
            object
                .instances()
                .iter()
                .map(move |instance| (object, instance))
        }) {
            if let Some(fresh) = fresh_label(&mut used, &mut next, instance.identify_id()) {
                rewrites.insert((object.id(), instance.instance_id()), fresh);
            }
        }
        if rewrites.is_empty() {
            return;
        }
        for object in &mut self.objects {
            let object_id = object.id();
            for instance in object
                .instances
                .iter_mut()
                .chain(&mut object.import_instances)
            {
                apply_label(instance, object_id, &rewrites);
            }
        }
        for plate in &mut self.plates {
            for entry in plate.instances_mut() {
                apply_plate_label(entry, &rewrites);
            }
        }
    }
}
