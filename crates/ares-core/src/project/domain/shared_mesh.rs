//! bbs_3mf.cpp:4931-5052; Model.cpp:1295-1307/2821-2824.
use super::{Point3d, ProjectMesh, ProjectObject, ProjectVolume, Transform3d, mesh::MeshGeometry};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct MeshPreparation {
    geometry: Arc<MeshGeometry>,
    pub(super) init_shift: Point3d,
    /// `ModelVolume::Source::mesh_offset` of a fresh mesh; a unit conversion keeps it.
    pub(super) source_shift: Point3d,
    pub(super) component: Transform3d,
    pub(super) key: i32,
}

pub(crate) fn center_vertices(vertices: &mut [[f32; 3]], shift: [f32; 3]) -> Option<Vec<[f32; 3]>> {
    let needs_raw = shift != [0.0; 3]
        && vertices.iter().any(|vertex| {
            [0, 1, 2]
                .iter()
                .any(|&axis| (vertex[axis] - shift[axis]) + shift[axis] != vertex[axis])
        });
    let raw = needs_raw.then(|| vertices.to_vec());
    for vertex in vertices {
        vertex[0] -= shift[0];
        vertex[1] -= shift[1];
        vertex[2] -= shift[2];
    }
    raw
}

impl MeshPreparation {
    pub(super) fn new(mesh: &ProjectMesh, component: Transform3d, key: i32) -> Self {
        Self {
            geometry: mesh.geometry.clone(),
            init_shift: Point3d::new(0.0, 0.0, 0.0),
            source_shift: Point3d::new(0.0, 0.0, 0.0),
            component,
            key,
        }
    }

    pub(super) fn set_geometry(&mut self, geometry: Arc<MeshGeometry>) {
        self.geometry = geometry;
    }
}

impl ProjectVolume {
    pub(in crate::project) fn local_mesh_center_shift(&self) -> [f64; 3] {
        let Point3d { x, y, z } = self.mesh_preparation.source_shift;
        [x, y, z]
    }

    pub(crate) fn init_mesh_center_shift(&self) -> [f64; 3] {
        let Point3d { x, y, z } = self.mesh_preparation.init_shift;
        [x, y, z]
    }

    pub(in crate::project) fn mesh_sharing_key(&self) -> u32 {
        self.mesh_preparation.key as u32
    }
}

pub(crate) fn materialize_meshes(objects: &mut [ProjectObject]) {
    // Split copies are generated first (bbs_3mf.cpp:2177), then the ordered
    // map m_objects; output/build order is independent.
    let mut order = (0..objects.len()).collect::<Vec<_>>();
    // `None` keeps the copies first, in their creation order.
    let key = |index: usize| {
        let object = &objects[index];
        (!object.is_split_copy()).then(|| (object.source_model_path(), object.id()))
    };
    order.sort_by(|&a, &b| key(a).cmp(&key(b)));
    let mut owners = BTreeMap::new();
    for index in order {
        for volume in &mut objects[index].volumes {
            let source = &volume.mesh_preparation;
            match owners.entry(source.key) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert((source.geometry.clone(), source.init_shift));
                    volume.mesh.geometry = source.geometry.clone();
                    volume.transform = source.component.translated(source.init_shift);
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    let (geometry, shift) = entry.get();
                    volume.mesh.geometry = geometry.clone();
                    // Shared shift is added AFTER component transformation,
                    // unlike fresh C * Translation(s); preserve current facets.
                    volume.transform = source.component.pretranslated(*shift);
                }
            }
        }
    }
}
