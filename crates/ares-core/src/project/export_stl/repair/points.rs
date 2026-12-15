//! The point order of the indexed mesh precedes orientation and hole filling.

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
    // Discard points orphaned by shell removal. Vertices appended during
    // fan splitting follow the original points in allocation order.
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
