//! The point order of the indexed mesh precedes orientation and hole filling.

use super::{Face, Failure, SliceError, Vertex};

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

pub(in crate::project::export_stl) fn exact_cleanup_sliced(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    let mut order = Order(Some(Vec::new()));
    let provenance =
        super::repair(vertices, faces, &mut order).map_err(|failure| match failure {
            Failure::NoVolume(error) | Failure::Unsupported(error) => error,
        })?;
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
    Ok(provenance)
}
