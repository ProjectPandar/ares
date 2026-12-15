//! Transform-phase repair of loaded volume meshes
//! (`OrcaSlicer.cpp:4909,5246-5261`; `Model.cpp:3029-3048`).
//!
//! Every volume is offered to the existing single-shell exact cleanup
//! (`MeshRepair.cpp::repair_its` exact branch, shared with STL export),
//! plus exact-planar hole fill for slicing and saved project export
//! (`docs/architecture/cli-repair-planar-hole-fill.md`).

use std::{
    collections::{HashMap, hash_map::Entry},
    sync::Arc,
};

use super::{ImportedStl, Point3d, Project, ProjectVolume, mesh::MeshGeometry};
use crate::{
    SliceError,
    project::{
        export_stl::{RepairFailure, exact_cleanup_indexed_sliced},
        facets_annotation::FacetsAnnotation,
    },
};

#[derive(Clone, Copy)]
enum OnNoVolume {
    KeepOriginal,
    ReturnError,
}

impl Project {
    pub(crate) fn repair_volumes_for_slicing(&mut self) -> Result<(), SliceError> {
        self.repair_all(OnNoVolume::KeepOriginal)
    }

    /// Saved project export still requires a successful repair.
    pub(in crate::project) fn repair_volumes(&mut self) -> Result<(), SliceError> {
        self.repair_all(OnNoVolume::ReturnError)
    }

    /// OrcaSlicer.cpp:5246-5258 visits every model before plate selection.
    fn repair_all(&mut self, on_empty: OnNoVolume) -> Result<(), SliceError> {
        let mut cache = HashMap::new();
        for object in &mut self.objects {
            for volume in &mut object.volumes {
                volume.repair_mesh(&mut cache, on_empty)?;
            }
        }
        Ok(())
    }
}

impl ImportedStl {
    pub fn repair_volume(&mut self) -> Result<(), SliceError> {
        self.volume
            .repair_mesh(&mut HashMap::new(), OnNoVolume::KeepOriginal)
    }
}

type CleanedGeometry = (Vec<Point3d>, Vec<[u32; 3]>, Vec<Vec<usize>>);

type FaceCache = HashMap<usize, Option<CleanedGeometry>>;

impl ProjectVolume {
    fn repair_mesh(
        &mut self,
        cache: &mut FaceCache,
        on_empty: OnNoVolume,
    ) -> Result<(), SliceError> {
        let geometry = self.mesh.geometry.clone();
        let key = self.mesh.geometry_identity();
        let cleaned = match cache.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(repair_geometry(&geometry, on_empty)?),
        };
        let Some((vertices, faces, provenance)) = cleaned.clone() else {
            // Model.cpp:3029-3048 keeps the mesh and its painting intact.
            return Ok(());
        };
        if faces == geometry.triangles && vertices.len() <= geometry.vertices.len() {
            return Ok(());
        }
        // Cleanup dropped faces. Leaf facet paint transplants by face
        // provenance (upstream remaps through its saved painting instead);
        // split paint and conflicting duplicate paint keep the refusal.
        let supported = remap_annotation(&self.mesh.supported_facets, &provenance)?;
        let mmu = remap_annotation(&self.mesh.mmu_segmentation_facets, &provenance)?;
        let fuzzy = remap_annotation(&self.mesh.fuzzy_skin_facets, &provenance)?;
        let seam = remap_annotation(&self.mesh.seam_facets, &provenance)?;
        let face_properties = remap_face_properties(&geometry.face_properties, &provenance);
        let replacement = Arc::new(geometry.with_triangles(vertices, faces, face_properties));
        self.mesh.supported_facets = supported;
        self.mesh.mmu_segmentation_facets = mmu;
        self.mesh.fuzzy_skin_facets = fuzzy;
        self.mesh.seam_facets = seam;
        self.mesh.geometry = replacement.clone();
        self.mesh_preparation.set_geometry(replacement);
        Ok(())
    }
}

fn remap_annotation(
    annotation: &FacetsAnnotation,
    provenance: &[Vec<usize>],
) -> Result<FacetsAnnotation, SliceError> {
    annotation.remap_onto(provenance).ok_or_else(|| {
        unsupported("mesh repair cannot remap facet paint state of a modified volume")
    })
}

fn remap_face_properties(properties: &[Box<str>], provenance: &[Vec<usize>]) -> Vec<Box<str>> {
    if properties.is_empty() {
        return Vec::new();
    }
    provenance
        .iter()
        .map(|group| match group.first() {
            Some(&source) => properties[source].clone(),
            // Filled faces have no source face; they carry the
            // default (empty) property. Facet annotations treat an
            // empty group the same way (no entry is remapped).
            None => Box::default(),
        })
        .collect()
}

fn repair_geometry(
    geometry: &MeshGeometry,
    on_empty: OnNoVolume,
) -> Result<Option<CleanedGeometry>, SliceError> {
    if geometry
        .vertices
        .iter()
        .any(|point| !(point.x.is_finite() && point.y.is_finite() && point.z.is_finite()))
    {
        return Err(unsupported("mesh repair refuses non-finite vertices"));
    }
    let mut vertices: Vec<[f32; 3]> = geometry
        .vertices
        .iter()
        .map(|point: &Point3d| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let mut faces: Vec<[usize; 3]> = geometry
        .triangles
        .iter()
        .map(|face| [face[0] as usize, face[1] as usize, face[2] as usize])
        .collect();
    let provenance = match exact_cleanup_indexed_sliced(&mut vertices, &mut faces) {
        Ok(None) => return Ok(None),
        Ok(Some(provenance)) => provenance,
        Err(RepairFailure::NoVolume(_)) if matches!(on_empty, OnNoVolume::KeepOriginal) => {
            return Ok(None);
        }
        Err(RepairFailure::NoVolume(error) | RepairFailure::Unsupported(error)) => {
            return Err(error);
        }
    };
    let faces: Result<Vec<[u32; 3]>, SliceError> = faces
        .into_iter()
        .map(|face| {
            face.iter()
                .map(|&index| {
                    u32::try_from(index).map_err(|_| {
                        SliceError::InvalidInput("repaired facet index out of range".into())
                    })
                })
                .collect::<Result<Vec<u32>, SliceError>>()
                .map(|indices| [indices[0], indices[1], indices[2]])
        })
        .collect();
    let vertices: Vec<Point3d> = vertices
        .into_iter()
        .map(|[x, y, z]| Point3d::new(f64::from(x), f64::from(y), f64::from(z)))
        .collect();
    Ok(Some((vertices, faces?, provenance)))
}

fn unsupported(reason: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(reason.to_owned())
}
