//! Shared print-object geometry layout (`Print.cpp:3155-3179,3427-3592`).

use std::collections::BTreeMap;

use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::{
    island_print_order::PreparedPostIslandPrintOrder,
    perimeters::classic::traversal::PostClassicTraversalPrintObject,
};

type SlotMap = BTreeMap<(usize, usize), usize>;

pub(in crate::project_slice) struct SharedLayout {
    full: Vec<(usize, usize)>,
    kept: Vec<bool>,
    owners: Vec<usize>,
    slots: SlotMap,
}

impl SharedLayout {
    pub(in crate::project_slice) fn new(
        objects: &[ResolvedProjectObject],
        reuse_shared: bool,
    ) -> Self {
        let mut full = Vec::new();
        let mut by_source = BTreeMap::new();
        for object in objects {
            let source = object.source_object_index;
            by_source.insert(source, object);
            for transform in 0..object.print_objects.len() {
                full.push((source, transform));
            }
        }
        let mut index = BTreeMap::new();
        for (slot, &identity) in full.iter().enumerate() {
            index.insert(identity, slot);
        }
        let redirect = if !reuse_shared || has_random_rotation(objects) {
            vec![None; full.len()]
        } else {
            full.iter()
                .map(|&identity| redirect_for(identity, &by_source, &index))
                .collect()
        };
        let (kept, owners, slots) = assign_slots(&full, &redirect);
        Self {
            full,
            kept,
            owners,
            slots,
        }
    }

    pub(in crate::project_slice) fn full_len(&self) -> usize {
        self.full.len()
    }

    pub(in crate::project_slice) fn geometry_len(&self) -> usize {
        self.slots.len()
    }

    pub(in crate::project_slice) fn keeps_full(&self, slot: usize) -> bool {
        self.kept[slot]
    }

    pub(in crate::project_slice) fn keeps(&self, source: usize, transform: usize) -> bool {
        self.slots.contains_key(&(source, transform))
    }

    pub(in crate::project_slice) fn owners(&self) -> &[usize] {
        &self.owners
    }

    pub(in crate::project_slice) fn owner_of(&self, identity: (usize, usize)) -> Option<usize> {
        let full = self.full.iter().position(|&item| item == identity)?;
        Some(self.owners[full])
    }

    pub(in crate::project_slice) fn identity(&self, full_index: usize) -> (usize, usize) {
        self.full[full_index]
    }
}

fn has_random_rotation(objects: &[ResolvedProjectObject]) -> bool {
    objects
        .iter()
        .flat_map(|object| &object.all_regions)
        .any(|region| {
            region.sparse_infill_rotate_template.0.contains(['~', '^'])
                || region.solid_infill_rotate_template.0.contains(['~', '^'])
        })
}

fn redirect_for(
    identity: (usize, usize),
    by_source: &BTreeMap<usize, &ResolvedProjectObject>,
    index: &SlotMap,
) -> Option<usize> {
    let (source, transform) = identity;
    let object = by_source[&source];
    let group = &object.print_objects[transform];
    let representative = group.representative;
    if representative == identity {
        return None;
    }
    let representative_slot = *index.get(&representative)?;
    let representative_object = by_source[&representative.0];
    let representative_group = &representative_object.print_objects[representative.1];
    if representative_group.representative != representative
        || group.transform != representative_group.transform
        || !same_geometry_inputs(object, representative_object)
    {
        return None;
    }
    Some(representative_slot)
}

fn assign_slots(
    full: &[(usize, usize)],
    redirect: &[Option<usize>],
) -> (Vec<bool>, Vec<usize>, SlotMap) {
    let mut kept = vec![false; full.len()];
    let mut owners = vec![usize::MAX; full.len()];
    let mut slots = SlotMap::new();
    let mut geometry_index = 0usize;
    for (slot, &identity) in full.iter().enumerate() {
        if let Some(representative) = redirect[slot]
            && kept[representative]
        {
            owners[slot] = owners[representative];
            continue;
        }
        kept[slot] = true;
        owners[slot] = geometry_index;
        slots.insert(identity, geometry_index);
        geometry_index += 1;
    }
    (kept, owners, slots)
}

fn same_geometry_inputs(
    object: &ResolvedProjectObject,
    representative: &ResolvedProjectObject,
) -> bool {
    object.object == representative.object
        && object.layer_candidates == representative.layer_candidates
        && object.gradient_volume_slots == representative.gradient_volume_slots
        && object.all_regions == representative.all_regions
}

fn expand<T: Clone>(values: &mut Vec<T>, owners: &[usize]) {
    let old = std::mem::take(values);
    *values = owners.iter().map(|&owner| old[owner].clone()).collect();
}

pub(in crate::project_slice) fn expand_island_order(
    prepared: &mut PreparedPostIslandPrintOrder,
    reuse_shared: bool,
) {
    let layout = {
        let traversal = &prepared
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .predecessor;
        SharedLayout::new(&traversal.resolved.objects, reuse_shared)
    };
    if layout.geometry_len() == layout.full_len() {
        return;
    }
    let owners = layout.owners();
    expand(&mut prepared.objects, owners);
    if !prepared.curled_lines.is_empty() {
        expand(&mut prepared.curled_lines, owners);
    }
    expand(&mut prepared.support_layers, owners);
    expand(&mut prepared.top_surfaces, owners);
    expand(&mut prepared.predecessor.objects, owners);
    let predecessor = &mut prepared.predecessor;
    let fill_entities = &mut predecessor.predecessor;
    let infill = &mut fill_entities.predecessor;
    let bridged = &mut infill.predecessor;
    let external = &mut bridged.predecessor;
    let horizontal = &mut external.predecessor;
    expand(&mut horizontal.objects, owners);
    let traversal = &mut horizontal.predecessor;
    let old = std::mem::take(&mut traversal.objects);
    traversal.objects = owners
        .iter()
        .enumerate()
        .map(|(full, &owner)| {
            let mut object = old[owner].clone();
            let (source, transform) = layout.identity(full);
            set_traversal_identity(&mut object, source, transform);
            object
        })
        .collect();
}

pub(in crate::project_slice) fn set_traversal_identity(
    object: &mut PostClassicTraversalPrintObject,
    source: usize,
    transform: usize,
) {
    let input = &mut object
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    input.object.set_identity(source, transform);
    for record in input.records.iter_mut().flatten() {
        record.source_object_index = source;
        record.transform_index = transform;
    }
}
