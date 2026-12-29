//! Worker-side section caps (`GLCanvas3D::_render_section_view_caps`, `GLGizmoMeasure` cut).

use serde_json::{Value, json};

use crate::SliceError;
use crate::geometry::section_cut::{ClippingPlane, cut_mesh};

use super::PlaterSession;

#[derive(Clone)]
pub(super) struct SectionCutCache {
    key: SectionCacheKey,
    json: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SectionCacheKey {
    plane: [u64; 4],
    matrix: [u64; 16],
    geometry: usize,
}

impl PlaterSession {
    /// Cut one volume's cap by a world plane `normal · x = offset`; returns JSON islands,
    /// world triangles (lifted 0.001 along the normal) and the plane-frame matrix.
    pub fn section_cut(
        &mut self,
        object: usize,
        instance: usize,
        volume: usize,
        normal: [f64; 3],
        offset: f64,
    ) -> Result<String, SliceError> {
        let obj = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput("no section object".into()))?;
        let inst = obj
            .instances()
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput("no section instance".into()))?;
        let vol = obj
            .volumes()
            .get(volume)
            .ok_or_else(|| SliceError::InvalidInput("no section volume".into()))?;
        let mesh = vol.mesh();
        let matrix = inst.transform().then(vol.transform());
        let rows = *matrix.as_matrix();
        let mut matrix_bits = [0u64; 16];
        for r in 0..4 {
            for c in 0..4 {
                matrix_bits[r * 4 + c] = rows[r][c].to_bits();
            }
        }
        let key = SectionCacheKey {
            plane: [
                normal[0].to_bits(),
                normal[1].to_bits(),
                normal[2].to_bits(),
                offset.to_bits(),
            ],
            matrix: matrix_bits,
            geometry: mesh.geometry_identity(),
        };
        if let Some(cached) = self.section_cuts.get(&(object, instance, volume))
            && cached.key == key
        {
            return Ok(cached.json.clone());
        }
        let vertices: Vec<[f32; 3]> = mesh
            .vertices()
            .iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect();
        let triangles = mesh.triangles();
        let plane = ClippingPlane::new(normal, offset)?;
        let limiting = ClippingPlane::new([0.0, 0.0, 1.0], 0.001)?;
        let cut = cut_mesh(&vertices, triangles, rows, plane, Some(limiting), true)?;
        let islands: Vec<Value> = cut
            .islands
            .iter()
            .map(|island| {
                let outline: Vec<Value> =
                    island.outline.iter().map(|p| json!([p[0], p[1]])).collect();
                let holes: Vec<Value> = island
                    .holes
                    .iter()
                    .map(|h| json!(h.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<_>>()))
                    .collect();
                let triangles: Vec<Value> = island
                    .triangles
                    .iter()
                    .map(|t| json!([t[0], t[1], t[2]]))
                    .collect();
                json!({"outline": outline, "holes": holes, "triangles": triangles})
            })
            .collect();
        let matrix_json: Vec<f64> = (0..4)
            .flat_map(|r| (0..4).map(move |c| cut.matrix[r][c]))
            .collect();
        let json = json!({"matrix": matrix_json, "islands": islands}).to_string();
        self.section_cuts.insert(
            (object, instance, volume),
            SectionCutCache {
                key,
                json: json.clone(),
            },
        );
        Ok(json)
    }
}
