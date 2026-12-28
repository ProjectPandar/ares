//! SeamPlacer.cpp::gather_enforcers_blockers.

mod contour;
mod intervals;
mod samples;

use crate::{
    Point3d, ProjectObject, ProjectVolume, ProjectVolumeType, SliceError, Transform3d,
    geometry::CoordinateScale,
    project::{
        effective_config::types::ResolvedPrintObjectConfig, facets_annotation::FacetSelector,
    },
};

use super::{
    mesh::{Triangle, TriangleMesh, Vec3, centered_transform},
    spatial::TriangleBvh,
};

pub(super) use samples::OVERSAMPLING;
pub(in crate::project_slice) use samples::{
    PaintCandidates, paint_candidates, select_central_enforcer,
};

fn painted_volumes(object: &ProjectObject) -> impl Iterator<Item = &ProjectVolume> {
    object.volumes().iter().filter(|volume| {
        matches!(
            volume.volume_type(),
            ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
        ) && !volume.mesh().seam_facets.mapping.is_empty()
    })
}

pub(in crate::project_slice) struct SeamPaint {
    enforcers: PaintSurface,
    blockers: PaintSurface,
    non_enforcers: PaintSurface,
}

impl SeamPaint {
    pub(super) fn from_object(
        object: &ProjectObject,
        group: &ResolvedPrintObjectConfig,
        scale: CoordinateScale,
    ) -> Result<Option<Self>, SliceError> {
        let mut volumes = painted_volumes(object).peekable();
        if volumes.peek().is_none() {
            return Ok(None);
        }
        let object_transform = centered_transform(object, group, scale);
        let mut enforcers = PaintFacets::default();
        let mut blockers = PaintFacets::default();
        let mut painted_non_green = PaintFacets::default();
        for volume in volumes {
            let mesh = volume.mesh();
            let annotation = &mesh.seam_facets;
            let states = annotation.used_states();
            // SeamPlacer.cpp:1114–1133 gathers only exact enforcers and blockers.
            if !states[1] && !states[2] {
                continue;
            }
            let selector = FacetSelector::deserialize(mesh, annotation)?;
            let transform = object_transform.then(volume.transform());
            enforcers.append(&selector, 1, transform);
            blockers.append(&selector, 2, transform);
            // SeamPlacer.cpp:1135–1137: none-state facets prove missing paint ends.
            painted_non_green.append(&selector, 0, transform);
        }
        if enforcers.triangles.is_empty() && blockers.triangles.is_empty() {
            return Ok(None);
        }
        // SeamPlacer.cpp:1142–1153: only green paint requires a coverage proof.
        let non_enforcers = if enforcers.triangles.is_empty() {
            PaintFacets::default()
        } else {
            let mut non_enforcers = painted_non_green;
            for volume in object.volumes().iter().filter(|volume| {
                matches!(
                    volume.volume_type(),
                    ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
                ) && volume.mesh().seam_facets.mapping.is_empty()
            }) {
                let transform = object_transform.then(volume.transform());
                let selector =
                    FacetSelector::deserialize(volume.mesh(), &volume.mesh().seam_facets)?;
                non_enforcers.append(&selector, 0, transform);
            }
            non_enforcers
                .triangles
                .extend(blockers.triangles.iter().copied());
            non_enforcers
        };
        Ok(Some(Self {
            enforcers: enforcers.into_surface(),
            blockers: blockers.into_surface(),
            non_enforcers: non_enforcers.into_surface(),
        }))
    }
}

#[derive(Default)]
struct PaintFacets {
    triangles: Vec<Triangle>,
    contour: Vec<contour::PaintEdge>,
}

impl PaintFacets {
    fn append(&mut self, selector: &FacetSelector, state: u8, transform: Transform3d) {
        let transform_vertices = |vertices: Vec<[f32; 3]>| -> Vec<Vec3> {
            vertices
                .into_iter()
                .map(|[x, y, z]| {
                    let point =
                        transform.transform_point(Point3d::new(x.into(), y.into(), z.into()));
                    Vec3::new(point.x as f32, point.y as f32, point.z as f32)
                })
                .collect()
        };
        let mirrored = transform.linear_determinant() < 0.0;
        let orient = |mut face: [u32; 3]| {
            if mirrored {
                face.swap(0, 2);
            }
            face
        };
        let ordinary = selector.ordinary_facets(state);
        let vertices = transform_vertices(ordinary.vertices);
        self.triangles
            .extend(ordinary.triangles.into_iter().map(|face| Triangle {
                vertices: orient(face).map(|vertex| vertices[vertex as usize]),
            }));

        // Determine edge incidence within this volume before appending its contour.
        let mut strict = selector.strict_facets(state);
        if mirrored {
            for face in &mut strict.triangles {
                *face = orient(*face);
            }
        }
        self.contour.extend(contour::edges(
            &transform_vertices(strict.vertices),
            &strict.triangles,
        ));
    }

    fn into_surface(self) -> PaintSurface {
        let mesh = TriangleMesh {
            triangles: self.triangles,
            normals: Vec::new(),
            negative_start: 0,
        };
        let tree = TriangleBvh::new(&mesh);
        PaintSurface {
            mesh,
            tree,
            contour: self.contour,
        }
    }
}

struct PaintSurface {
    mesh: TriangleMesh,
    tree: TriangleBvh,
    contour: Vec<contour::PaintEdge>,
}

impl PaintSurface {
    fn near(&self, position: Vec3, radius: f32) -> bool {
        self.tree.any_in_radius(&self.mesh, position, radius)
    }

    fn intersects_box(&self, low: Vec3, high: Vec3) -> bool {
        self.tree.any_intersecting_box(low, high)
    }
}
