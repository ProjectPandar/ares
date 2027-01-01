//! Public session queries for the texture bake (painted parts, layers, anchor, drops, frame).

use super::super::PlaterSession;
use crate::Point3d;
use crate::SliceError;
use crate::texture_displacement::{
    TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
    TextureProjectionMethod, Transform3d, texture_displacement_bake_frame,
    texture_displacement_patch_frame, texture_displacement_vertex_normals,
};

#[derive(Clone, Debug)]
pub struct TextureDisplacementBakeVolume {
    pub volume_id: u32,
    pub base_mesh: crate::texture_bake::IndexedTriangleSet,
    pub layers: Vec<TextureDisplacementLayer>,
    pub facets: TextureDisplacementFacetsData,
    pub options: TextureDisplacementOptions,
    pub volume_to_world: Transform3d,
    pub texture_anchor: [f64; 3],
    pub resting_drop: f32,
}

impl PlaterSession {
    /// The Fast shader's cylindrical/spherical frame, in the bake's world frame
    /// (`GLGizmoTextureDisplacement::layer_projection_frame`, `:1446-1465`).
    pub fn texture_layer_projection_frame(
        &self,
        object: u32,
        slot: i32,
    ) -> Result<(i32, [f32; 3], [f32; 3], [f32; 3], [f32; 3]), SliceError> {
        let (layers, _) = self.project.texture_layers_and_options(object)?;
        let Some(layer) = layers.iter().find(|layer| layer.slot == slot) else {
            return Ok((
                0,
                [0.0; 3],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            ));
        };
        let mode = match layer.projection_method {
            TextureProjectionMethod::Cylindrical => 1,
            TextureProjectionMethod::Spherical => 2,
            TextureProjectionMethod::ViewProjected if !layer.view_project_projective => 4,
            _ => {
                return Ok((
                    0,
                    [0.0; 3],
                    [0.0, 0.0, 1.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                ));
            }
        };
        if mode == 4 {
            let owner = self.project.texture_object_parts(object)?[0];
            let transform = self.texture_volume_to_world(object, owner)?;
            let frame = texture_displacement_bake_frame(&transform, None);
            let local = |v: [f32; 3]| {
                let a = frame.transform_point(Point3d::new(0.0, 0.0, 0.0));
                let p = frame.transform_point(Point3d::new(
                    f64::from(v[0]),
                    f64::from(v[1]),
                    f64::from(v[2]),
                ));
                let d = [p.x - a.x, p.y - a.y, p.z - a.z];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if len > 1e-9 {
                    [
                        (d[0] / len) as f32,
                        (d[1] / len) as f32,
                        (d[2] / len) as f32,
                    ]
                } else if v[0] == 1.0 && v[1] == 0.0 && v[2] == 0.0 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                }
            };
            let right = local(layer.view_project_right);
            let up = local(layer.view_project_up);
            let center = frame.transform_point(Point3d::new(0.0, 0.0, 0.0));
            return Ok((
                4,
                [center.x as f32, center.y as f32, center.z as f32],
                [0.0, 0.0, 1.0],
                right,
                up,
            ));
        }
        let owner = self.project.texture_object_parts(object)?[0];
        let painted = self.texture_painted_facets((object, owner), slot as u8)?;
        let start = painted.counts.first().copied().unwrap_or(0) as usize * 9;
        let floats = painted.positions.get(start..).unwrap_or_default();
        let mut patch = crate::texture_bake::IndexedTriangleSet::default();
        for leaf in floats.as_chunks::<9>().0 {
            let base = patch.vertices.len() as u32;
            for corner in 0..3 {
                patch
                    .vertices
                    .push([leaf[corner * 3], leaf[corner * 3 + 1], leaf[corner * 3 + 2]]);
            }
            patch.indices.push([base, base + 1, base + 2]);
        }
        let transform = self.texture_volume_to_world(object, owner)?;
        let frame = texture_displacement_bake_frame(&transform, None);
        for v in &mut patch.vertices {
            let p = frame.transform_point(Point3d::new(
                f64::from(v[0]),
                f64::from(v[1]),
                f64::from(v[2]),
            ));
            *v = [p.x as f32, p.y as f32, p.z as f32];
        }
        let entry = self.project.texture_part(object, owner)?;
        let mut mesh = crate::texture_bake::IndexedTriangleSet {
            vertices: entry
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
            indices: entry.mesh().triangles().to_vec(),
        };
        for v in &mut mesh.vertices {
            let p = frame.transform_point(Point3d::new(
                f64::from(v[0]),
                f64::from(v[1]),
                f64::from(v[2]),
            ));
            *v = [p.x as f32, p.y as f32, p.z as f32];
        }
        let normals = texture_displacement_vertex_normals(&mesh);
        let (center, axis, _) = texture_displacement_patch_frame(&patch, &normals);
        Ok((mode, center, axis, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]))
    }

    pub fn texture_painted_parts(&self, object: u32) -> Result<Vec<u32>, SliceError> {
        self.project.texture_painted_parts(object)
    }

    pub fn texture_layers_for_part(
        &self,
        object: u32,
        part: u32,
    ) -> Result<Vec<TextureDisplacementLayer>, SliceError> {
        let all_parts = self.project.texture_object_parts(object)?;
        let owner = all_parts[0];
        let (mut layers, _) = self.project.texture_layers_and_options(object)?;
        if part != owner {
            for layer in &mut layers {
                layer.lscm_seam_edges.clear();
                layer.islands.clear();
                layer.island_groups.clear();
                layer.lscm_uv_overrides.clear();
            }
        }
        Ok(layers)
    }

    pub fn texture_anchor(&self, object: u32) -> Result<[f64; 3], SliceError> {
        let owner = self.project.texture_object_parts(object)?[0];
        Ok(self.texture_volume_to_world(object, owner)?.translation())
    }

    pub fn texture_resting_drops(
        &self,
        object: u32,
        parts: &[u32],
    ) -> Result<Vec<f32>, SliceError> {
        let all_parts = self.project.texture_object_parts(object)?;
        let mut bottoms = Vec::new();
        for &part in &all_parts {
            let entry = self.project.texture_part(object, part)?;
            let transform = self.texture_volume_to_world(object, part)?;
            let bottom = entry
                .mesh()
                .transformed_bounding_box(transform)
                .map(|(min, _)| min[2])
                .unwrap_or(0.0);
            bottoms.push((part, bottom));
        }
        let object_bottom = bottoms
            .iter()
            .map(|&(_, b)| b)
            .fold(f64::INFINITY, f64::min);
        Ok(parts
            .iter()
            .map(|part| {
                let bottom = bottoms
                    .iter()
                    .find(|&&(id, _)| id == *part)
                    .map_or(0.0, |&(_, b)| b);
                (bottom - object_bottom) as f32
            })
            .collect())
    }

    pub fn prepare_texture_frame(&self, object: u32, part: u32) -> Result<Transform3d, SliceError> {
        let all_parts = self.project.texture_object_parts(object)?;
        if all_parts.len() < 2 {
            return Ok(Transform3d::IDENTITY);
        }
        let anchor = self.texture_anchor(object)?;
        let transform = self.texture_volume_to_world(object, part)?;
        Ok(texture_displacement_bake_frame(&transform, Some(anchor)))
    }

    pub fn texture_displacement_bake_volume(
        &self,
        object: u32,
        part: u32,
    ) -> Result<TextureDisplacementBakeVolume, SliceError> {
        let entry = self.project.texture_part(object, part)?;
        let base = crate::texture_bake::IndexedTriangleSet {
            vertices: entry
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
            indices: entry.mesh().triangles().to_vec(),
        };
        let layers = self.texture_layers_for_part(object, part)?;
        let (_, options) = self.project.texture_layers_and_options(object)?;
        let facets = TextureDisplacementFacetsData {
            slots: entry.mesh().texture_displacement_facets.clone(),
        };
        let transform = self.texture_volume_to_world(object, part)?;
        let anchor = self.texture_anchor(object)?;
        let drops = self.texture_resting_drops(object, &[part])?;
        Ok(TextureDisplacementBakeVolume {
            volume_id: part,
            base_mesh: base,
            layers,
            facets,
            options,
            volume_to_world: transform,
            texture_anchor: anchor,
            resting_drop: drops[0],
        })
    }
}
