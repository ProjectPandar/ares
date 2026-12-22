//! Vertex numbering through cleaning, boundary joins and shell separation.

use super::{Face, Failure, Vertex, multi};

/// Both border union roots and the cleaned point table follow the first
/// surviving corner of each selected vertex (MeshRepair.cpp:441-451).
pub(super) fn first_use(faces: &[Face], mut selected: Vec<bool>) -> impl Iterator<Item = usize> {
    faces
        .iter()
        .flatten()
        .copied()
        .filter(move |&v| std::mem::take(&mut selected[v]))
}

/// Raw STL writes coordinates directly and needs no vertex permutation.
pub(super) struct Order(pub(super) Option<Vec<usize>>);

impl Order {
    pub(super) fn cleaned(&mut self, faces: &[Face], count: usize) {
        if let Some(order) = &mut self.0 {
            order.extend(first_use(faces, vec![true; count]));
        }
    }

    pub(super) fn remainder(&mut self, faces: &[Face], count: usize) -> Remainder<'_> {
        let start = self.0.as_ref().map_or(0, Vec::len);
        self.cleaned(faces, count);
        Remainder {
            order: self.0.as_mut(),
            start,
            first_copy: count,
        }
    }

    pub(super) fn taken(&mut self, shell: &[Face]) {
        // extract_group sorts the indices of each closed take (:265-284).
        if let Some(order) = &mut self.0 {
            let mut vertices: Vec<_> = shell.iter().flatten().copied().collect();
            vertices.sort_unstable();
            vertices.dedup();
            order.extend(vertices);
        }
    }

    pub(super) fn clear(&mut self) {
        if let Some(order) = &mut self.0 {
            order.clear();
        }
    }
}

/// Only the remainder participates in collection. Earlier closed takes
/// already have their final vertex order.
pub(super) struct Remainder<'a> {
    order: Option<&'a mut Vec<usize>>,
    start: usize,
    first_copy: usize,
}

impl Remainder<'_> {
    pub(super) fn split(
        &mut self,
        count: usize,
        faces: &[Face],
        shells: &[Vec<usize>],
        unit_sizes: &[usize],
    ) {
        let Some(order) = self.order.as_mut() else {
            return;
        };
        let mut owner = vec![usize::MAX; count];
        for (i, shell) in shells.iter().enumerate() {
            for v in shell.iter().flat_map(|&f| faces[f]) {
                owner[v] = i;
            }
        }

        // Boundary joins leave gaps even in a single shell (MeshRepair.cpp:1064–1069).
        let mut slots = order.split_off(self.start);
        slots.extend(self.first_copy..count);
        compact(&mut slots, |v| owner[v] != usize::MAX);
        if shells.len() == 1 {
            order.extend(slots);
            return;
        }

        // The first shell in each unit keeps its mesh. Copy the other
        // shells in ascending slot order before collecting the retained
        // mesh a second time (MeshRepair.cpp:312–335).
        let mut retained = Vec::with_capacity(shells.len());
        for &size in unit_sizes {
            let first = retained.len();
            retained.resize(first + size, first);
        }
        let mut tables = vec![Vec::new(); shells.len()];
        for v in slots {
            let shell = owner[v];
            tables[retained[shell]].push(v);
            if retained[shell] != shell {
                tables[shell].push(v);
            }
        }
        for (i, mut table) in tables.into_iter().enumerate() {
            if retained[i] == i {
                compact(&mut table, |v| owner[v] == i);
            }
            order.extend(table);
        }
    }
}

// Surface_mesh.h:2605–2615 fills the first gap from the last live slot.
fn compact(slots: &mut Vec<usize>, live: impl Fn(usize) -> bool) {
    let mut i = 0;
    while i < slots.len() {
        if live(slots[i]) {
            i += 1;
        } else {
            slots.swap_remove(i);
        }
    }
}

// MeshRepair.cpp:340–364,1081–1087 takes closed parts by original index
// before clean_soup can weld equal positions belonging to distinct shells.
fn unchanged_volume(vertices: &[Vertex], faces: &[Face]) -> bool {
    let shells: Vec<Vec<Face>> = multi::partition(vertices.len(), faces)
        .into_iter()
        .map(|part| part.into_iter().map(|index| faces[index]).collect())
        .collect();
    !shells.is_empty()
        && multi::classify_shells(vertices, &shells).is_ok_and(|changes| {
            !changes.remove.contains(&true) && !changes.reverse.contains(&true)
        })
}

pub(in crate::project) fn exact_cleanup_sliced(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Option<Vec<Vec<usize>>>, Failure> {
    if unchanged_volume(vertices, faces) {
        // repair_its skips mesh serialization when stats.modified is false.
        return Ok(None);
    }
    let mut order = Order(Some(Vec::new()));
    let provenance = super::repair(vertices, faces, &mut order)?;
    // Rebuild vertices in shell order from the order log, then any remainder.
    let mut used = vec![false; vertices.len()];
    for &index in faces.iter().flatten() {
        used[index] = true;
    }
    let mut remap = vec![0; vertices.len()];
    let mut compacted = Vec::new();
    for index in order.0.into_iter().flatten().chain(0..vertices.len()) {
        if std::mem::take(&mut used[index]) {
            remap[index] = compacted.len();
            compacted.push(vertices[index]);
        }
    }
    for index in faces.iter_mut().flatten() {
        *index = remap[*index];
    }
    *vertices = compacted;
    Ok(Some(provenance))
}
