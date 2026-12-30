//! bbs_3mf.cpp:4931-5052; Model.cpp:1295-1307/2821-2824.
use super::{
    Point3d, Project, ProjectMesh, ProjectObject, ProjectVolume, Transform3d, mesh::MeshGeometry,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct MeshPreparation {
    geometry: Arc<MeshGeometry>,
    pub(super) init_shift: Point3d,
    /// `ModelVolume::Source::mesh_offset` of a fresh mesh; a unit conversion keeps it.
    pub(super) source_shift: Point3d,
    pub(super) component: Transform3d,
    pub(super) key: i32,
}

/// `ModelObject::add_volume` -> `ModelVolume::center_geometry_after_creation`
/// (`Model.cpp:2793-2808`) followed by `ModelObject::raw_mesh` (`Model.cpp:1703-1711`):
/// the float centering subtraction and the volume matrix translation in double, cast back
/// to float. Bed STL contour uses it because `BedShapePanel::load_stl` takes `raw_mesh()`.
pub(crate) fn raw_stl_mesh_vertices(vertices: &[[f32; 3]]) -> Vec<[f32; 3]> {
    if vertices.is_empty() {
        return Vec::new();
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    let center: [f64; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
    let center_f32: [f32; 3] = center.map(|value| value as f32);
    let mut centered = vertices.to_vec();
    let _ = center_vertices(&mut centered, center_f32);
    centered
        .into_iter()
        .map(|vertex| std::array::from_fn(|axis| (f64::from(vertex[axis]) + center[axis]) as f32))
        .collect()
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

    pub(super) fn clear_offset(&mut self, component: Transform3d) {
        self.init_shift = Point3d::new(0.0, 0.0, 0.0);
        self.component = component;
    }
}

impl ProjectVolume {
    pub(crate) fn mesh_stat_reset(&self) -> bool {
        self.mesh_stat_reset
    }

    pub(crate) fn replace_mesh(&mut self, mesh: ProjectMesh) {
        let geometry = mesh.geometry.clone();
        self.mesh = mesh;
        self.mesh_preparation.set_geometry(geometry);
        self.reset_live_mesh_preparation();
        self.mesh_stat_reset = true;
    }

    pub(crate) fn local_mesh_center_shift(&self) -> [f64; 3] {
        let Point3d { x, y, z } = self.mesh_preparation.source_shift;
        [x, y, z]
    }

    pub(crate) fn set_local_mesh_center_shift(&mut self, shift: [f64; 3]) {
        self.mesh_preparation.source_shift = Point3d::new(shift[0], shift[1], shift[2]);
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
                    entry.insert((
                        source.geometry.clone(),
                        source.init_shift,
                        volume.mesh.stats_volume,
                    ));
                    volume.mesh.geometry = source.geometry.clone();
                    volume.transform = source.component.translated(source.init_shift);
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    let (geometry, shift, stats_volume) = entry.get();
                    volume.mesh.geometry = geometry.clone();
                    volume.mesh.stats_volume = *stats_volume;
                    // bbs_3mf.cpp:5379-5381: the shift is in mesh coordinates, so it goes
                    // through the component's rotation and scale like the first use.
                    volume.transform = source.component.translated(*shift);
                }
            }
        }
    }
}

impl Project {
    /// Count `its_convex_hull` failures emitted during 3MF volume import:
    /// once in `ModelVolume` construction before centering (`Model.hpp:1219-1220`,
    /// fresh meshes with `> 1` facets) and once in `bbs_3mf.cpp:5364,5573` after
    /// centering.
    pub fn failed_convex_hull_count(&self) -> usize {
        let mut seen_shared = BTreeSet::new();
        let mut failures = 0;
        for volume in self.objects().iter().flat_map(|object| object.volumes()) {
            let shared = !seen_shared.insert(volume.mesh_sharing_key());
            if volume.mesh().convex_hull_3d().is_some() {
                continue;
            }
            failures += 1 + usize::from(!shared && pre_center_hull_failed(volume));
        }
        failures
    }

    /// Embedded `Metadata/project_settings.config` parse error captured at load
    /// (`bbs_3mf.cpp:2806-2810`), logged once during first-3MF admission.
    pub fn embedded_settings_parse_error(&self) -> Option<&str> {
        self.documents().project_settings_raw.embedded_parse_error()
    }
}

fn pre_center_hull_failed(volume: &ProjectVolume) -> bool {
    if volume.mesh().triangles().len() <= 1 {
        return false;
    }
    let shift = volume.local_mesh_center_shift();
    let pre_center: Vec<[f32; 3]> = volume
        .mesh()
        .vertices()
        .iter()
        .map(|vertex| {
            [
                vertex.x as f32 + shift[0] as f32,
                vertex.y as f32 + shift[1] as f32,
                vertex.z as f32 + shift[2] as f32,
            ]
        })
        .collect();
    crate::geometry::convex_hull_3d(&pre_center).is_none()
}

/// `ModelVolume::scale_geometry_after_creation` (`Model.cpp:3130-3138`) and the
/// shared mesh scale (`Plater` model file unit answer and CLI `--convert-unit`):
/// snapshot the shared hull BEFORE scaling the shared geometry, give every sharer
/// its own hull, scale shared stats/vertices once, then scale only the visited
/// volume's own hull, offset and source flags.
pub(crate) fn scale_shared_volume(
    objects: &mut [ProjectObject],
    object_index: usize,
    volume_index: usize,
    factor: f32,
) {
    let identity = objects[object_index].volumes[volume_index]
        .mesh()
        .geometry_identity();
    let locations: Vec<(usize, usize)> = objects
        .iter()
        .enumerate()
        .flat_map(|(object_index, object)| {
            object
                .volumes()
                .iter()
                .enumerate()
                .filter_map(move |(volume_index, volume)| {
                    (volume.mesh().geometry_identity() == identity)
                        .then_some((object_index, volume_index))
                })
        })
        .collect();
    if locations.iter().any(|&(object_index, volume_index)| {
        !objects[object_index].volumes[volume_index]
            .mesh
            .has_own_hull()
    }) && let Some(hull) = {
        let (object_index, volume_index) = locations[0];
        objects[object_index].volumes[volume_index]
            .mesh()
            .shared_hull_snapshot()
    } {
        for &(object_index, volume_index) in &locations {
            let mesh = &mut objects[object_index].volumes[volume_index].mesh;
            if !mesh.has_own_hull() {
                mesh.set_own_hull(Arc::clone(&hull));
            }
        }
    }
    for &(object_index, volume_index) in &locations {
        objects[object_index].volumes[volume_index]
            .mesh
            .scale_stats_volume(factor);
    }
    let (first_object, first_volume) = locations[0];
    Arc::make_mut(&mut objects[first_object].volumes[first_volume].mesh.geometry).scale(factor);
    let replacement = objects[first_object].volumes[first_volume]
        .mesh
        .geometry
        .clone();
    for &(object_index, volume_index) in &locations {
        let volume = &mut objects[object_index].volumes[volume_index];
        volume.mesh.geometry = replacement.clone();
        volume.mesh_preparation.set_geometry(replacement.clone());
    }
    let volume = &mut objects[object_index].volumes[volume_index];
    volume.mesh.scale_own_hull(factor);
    let matrix = volume.transform.to_column_major();
    let offset = Point3d::new(matrix[12], matrix[13], matrix[14]);
    let scale = f64::from(factor);
    volume.transform = volume
        .transform
        .without_translation()
        .pretranslated(Point3d::new(
            offset.x * scale,
            offset.y * scale,
            offset.z * scale,
        ));
    match factor {
        1000.0 => volume.source_provenance.converted_from_meters = true,
        25.4 => volume.source_provenance.converted_from_inches = true,
        _ => {}
    }
    volume.mesh_preparation.component = volume.transform;
    volume.mesh_preparation.init_shift = Point3d::new(0.0, 0.0, 0.0);
}
