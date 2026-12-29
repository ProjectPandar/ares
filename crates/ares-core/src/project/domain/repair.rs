//! Transform-phase repair of loaded volume meshes
//! (`OrcaSlicer.cpp:4909,5246-5261`; `Model.cpp:3029-3048`).
//!
//! Every volume runs through `MeshRepair.cpp::repair_its`, shared with STL
//! export (`docs/architecture/cli-repair-soup-order.md`).

use std::{collections::HashMap, sync::Arc};

use super::{
    CliModel, ImportedStl, Point3d, Project, ProjectObject, ProjectVolume, mesh::MeshGeometry,
};
use crate::{
    SliceError,
    project::{
        export_stl::{RepairFailure, repair_volume},
        facets_annotation::FacetsAnnotation,
    },
};

impl Project {
    /// OrcaSlicer.cpp:5246-5258 visits every volume before slicing or exporting.
    pub fn repair_volumes(&mut self) -> Result<(), SliceError> {
        let repaired = repair_objects(&mut self.objects)?;
        // Each repaired volume gets a fresh ObjectBase id in Native; the
        // recursive volume id stride also advances the global label counter.
        let added = super::object_id::ObjectIdCounter::volume_ids(repaired);
        self.cli_loaded_object_id = self.cli_loaded_object_id.saturating_add(added);
        self.cli_repair_id_offset = self.cli_repair_id_offset.saturating_add(added);
        Ok(())
    }
}

impl ImportedStl {
    pub fn repair_volume(&mut self) -> Result<(), SliceError> {
        if self.volume.repair_mesh(&mut RepairCache::default())? {
            self.cli_repair_id_offset = self
                .cli_repair_id_offset
                .saturating_add(super::object_id::ObjectIdCounter::volume_ids(1));
        }
        Ok(())
    }
}

impl CliModel {
    /// `OrcaSlicer.cpp:5246-5260`: `repair` runs `ModelVolume::repair` on
    /// every loaded model volume regardless of input format.
    pub fn repair_volumes(&mut self) -> Result<(), SliceError> {
        match self {
            Self::Stl(stl) => stl.repair_volume(),
            Self::Obj(volume, _) | Self::Drc(volume, _) => {
                volume.repair_mesh(&mut RepairCache::default()).map(|_| ())
            }
            Self::Amf(objects, _, _) => repair_objects(objects).map(|_| ()),
            Self::Plain(project, _) | Self::Saved(project) => project.repair_volumes(),
            Self::Prepared(prepared) => repair_objects(&mut prepared.objects).map(|_| ()),
        }
    }
}

fn repair_objects(objects: &mut [ProjectObject]) -> Result<usize, SliceError> {
    let mut cache = RepairCache::default();
    let mut repaired = 0;
    for object in objects {
        for volume in &mut object.volumes {
            if volume.repair_mesh(&mut cache)? {
                repaired += 1;
            }
        }
    }
    Ok(repaired)
}

type CleanedGeometry = (Vec<Point3d>, Vec<[u32; 3]>, Vec<Vec<usize>>);

#[derive(Default)]
pub(crate) struct RepairCache(HashMap<usize, GeometryRepair>);

#[derive(Clone)]
enum GeometryRepair {
    Unchanged,
    Repaired(CleanedGeometry),
    Failed(String),
}

/// One `ModelVolume::repair` result (Model.cpp:3042-3059).
pub(crate) enum VolumeRepair {
    Unchanged,
    Repaired,
    Failed(String),
}

impl ProjectVolume {
    pub(crate) fn repair_mesh(&mut self, cache: &mut RepairCache) -> Result<bool, SliceError> {
        Ok(matches!(
            self.repair_mesh_detailed(cache, true)?,
            VolumeRepair::Repaired
        ))
    }

    /// `ModelVolume::repair(keep_painting, ...)`: failure leaves the mesh and paint intact.
    pub(crate) fn repair_mesh_detailed(
        &mut self,
        cache: &mut RepairCache,
        keep_painting: bool,
    ) -> Result<VolumeRepair, SliceError> {
        let geometry = self.mesh.geometry.clone();
        let key = self.mesh.geometry_identity();
        let cleaned = match cache.0.get(&key) {
            Some(entry) => entry.clone(),
            None => {
                let entry = repair_geometry(&geometry)?;
                cache.0.insert(key, entry.clone());
                entry
            }
        };
        let (vertices, faces, provenance) = match cleaned {
            GeometryRepair::Unchanged => return Ok(VolumeRepair::Unchanged),
            GeometryRepair::Failed(reason) => return Ok(VolumeRepair::Failed(reason)),
            GeometryRepair::Repaired(cleaned) => cleaned,
        };
        let source_vertices: Vec<[f32; 3]> = geometry
            .vertices()
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect();
        let target_vertices: Vec<[f32; 3]> = vertices
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect();
        let remap_geometry = RemapGeometry {
            source_vertices: &source_vertices,
            source_triangles: &geometry.triangles,
            target_vertices: &target_vertices,
            target_triangles: &faces,
        };
        let (face_properties, annotations) = if keep_painting {
            let supported =
                remap_annotation(&self.mesh.supported_facets, &provenance, &remap_geometry)?;
            let mmu = remap_annotation(
                &self.mesh.mmu_segmentation_facets,
                &provenance,
                &remap_geometry,
            )?;
            let fuzzy =
                remap_annotation(&self.mesh.fuzzy_skin_facets, &provenance, &remap_geometry)?;
            let seam = remap_annotation(&self.mesh.seam_facets, &provenance, &remap_geometry)?;
            (
                remap_face_properties(&geometry.face_properties, &provenance),
                Some((supported, mmu, fuzzy, seam)),
            )
        } else {
            // `restore_painting(std::nullopt)` resets extra facets (Model.cpp:2160-2205).
            (Vec::new(), None)
        };
        if let Some((supported, mmu, fuzzy, seam)) = annotations {
            self.mesh.supported_facets = supported;
            self.mesh.mmu_segmentation_facets = mmu;
            self.mesh.fuzzy_skin_facets = fuzzy;
            self.mesh.seam_facets = seam;
        } else {
            self.mesh.supported_facets = FacetsAnnotation::default();
            self.mesh.mmu_segmentation_facets = FacetsAnnotation::default();
            self.mesh.fuzzy_skin_facets = FacetsAnnotation::default();
            self.mesh.seam_facets = FacetsAnnotation::default();
        }
        let replacement = Arc::new(geometry.with_triangles(vertices, faces, face_properties));
        self.mesh.geometry = replacement.clone();
        self.mesh.stats_volume = None;
        self.mesh.clear_own_hull();
        self.mesh_preparation.set_geometry(replacement);
        Ok(VolumeRepair::Repaired)
    }
}

struct RemapGeometry<'a> {
    source_vertices: &'a [[f32; 3]],
    source_triangles: &'a [[u32; 3]],
    target_vertices: &'a [[f32; 3]],
    target_triangles: &'a [[u32; 3]],
}

fn remap_annotation(
    annotation: &FacetsAnnotation,
    provenance: &[Vec<usize>],
    geometry: &RemapGeometry<'_>,
) -> Result<FacetsAnnotation, SliceError> {
    if let Some(remapped) = annotation.remap_onto(provenance) {
        return Ok(remapped);
    }
    remap_painting_spatial(
        annotation,
        geometry.source_vertices,
        geometry.source_triangles,
        geometry.target_vertices,
        geometry.target_triangles,
    )
}

/// Spatial `TriangleSelector::remap_painting` shared by Fix Model and split.
pub(crate) fn remap_painting_spatial(
    annotation: &FacetsAnnotation,
    source_vertices: &[[f32; 3]],
    source_triangles: &[[u32; 3]],
    target_vertices: &[[f32; 3]],
    target_triangles: &[[u32; 3]],
) -> Result<FacetsAnnotation, SliceError> {
    crate::project::facets_annotation::remap_painting(
        annotation,
        source_vertices,
        source_triangles,
        target_vertices,
        target_triangles,
    )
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

fn repair_geometry(geometry: &MeshGeometry) -> Result<GeometryRepair, SliceError> {
    if geometry
        .vertices()
        .iter()
        .any(|point| !(point.x.is_finite() && point.y.is_finite() && point.z.is_finite()))
    {
        return Err(unsupported("mesh repair refuses non-finite vertices"));
    }
    let mut vertices: Vec<[f32; 3]> = geometry
        .vertices()
        .iter()
        .map(|point: &Point3d| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let mut faces: Vec<[usize; 3]> = geometry
        .triangles
        .iter()
        .map(|face| [face[0] as usize, face[1] as usize, face[2] as usize])
        .collect();
    let provenance = match repair_volume(&mut vertices, &mut faces) {
        Ok(Some(provenance)) => provenance,
        Ok(None) => return Ok(GeometryRepair::Unchanged),
        Err(RepairFailure::NoVolume) => {
            return Ok(GeometryRepair::Failed(
                "The mesh does not enclose any volume.".to_owned(),
            ));
        }
        Err(RepairFailure::Unsupported(error)) => return Err(error),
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
    Ok(GeometryRepair::Repaired((vertices, faces?, provenance)))
}

fn unsupported(reason: &str) -> SliceError {
    SliceError::UnsupportedProjectFeature(reason.to_owned())
}
