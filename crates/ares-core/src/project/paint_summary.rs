//! PaintCLI.cpp:137-208: structured summary of the facet paint stored on
//! the loaded model (supports, seam, MMU segmentation, fuzzy skin).

use serde_json::{Map, Value, json};

use super::{
    domain::{Project, ProjectMesh, ProjectVolumeType},
    facets_annotation::{FacetSelector, FacetsAnnotation},
};
use crate::SliceError;

const NOTE: &str = "Coordinates are mesh-local (each volume's own frame). \
                    Paint gizmos operate in this frame.";
const ENFORCER_BLOCKER_STATES: [(u8, &str); 2] = [(1, "ENFORCER"), (2, "BLOCKER")];
const FUZZY_SKIN_STATES: [(u8, &str); 1] = [(1, "FUZZY_SKIN")];
const MMU_MAX_STATE: u8 = 32;

mod format;
mod utf8_replace;

pub use format::paint_summary_json;
pub use utf8_replace::replace_invalid_utf8;

/// The paint summary document for one loaded project (`inspect_to_json`).
pub fn paint_summary(project: &Project, sources: &[String]) -> Result<Value, SliceError> {
    let mut objects = Vec::with_capacity(project.objects().len());
    let mut total_volumes = 0usize;
    let mut total_painted_volumes = 0usize;
    let mut total_painted_facets = 0usize;
    for (object_index, object) in project.objects().iter().enumerate() {
        let mut volumes = Vec::with_capacity(object.volumes().len());
        for (volume_index, volume) in object.volumes().iter().enumerate() {
            let mesh = volume.mesh();
            let mut painted = 0usize;
            let (supports, count) =
                paint_layer(mesh, &mesh.supported_facets, &ENFORCER_BLOCKER_STATES)?;
            painted += count;
            let (seam, count) = paint_layer(mesh, &mesh.seam_facets, &ENFORCER_BLOCKER_STATES)?;
            painted += count;
            let mmu_states: Vec<(u8, String)> = (1..=MMU_MAX_STATE)
                .map(|state| (state, format!("extruder_{state}")))
                .collect();
            let (mmu, count) = paint_owned_layer(mesh, &mesh.mmu_segmentation_facets, &mmu_states)?;
            painted += count;
            let (fuzzy, count) = paint_layer(mesh, &mesh.fuzzy_skin_facets, &FUZZY_SKIN_STATES)?;
            painted += count;
            total_volumes += 1;
            total_painted_facets += painted;
            if painted > 0 {
                total_painted_volumes += 1;
            }
            volumes.push(json!({
                "index": volume_index,
                "name": replace_invalid_utf8(volume.name().as_bytes()),
                "n_facets": mesh.triangles().len(),
                "is_model_part": volume.volume_type() == ProjectVolumeType::ModelPart,
                "bbox_mesh_local": mesh_bounding_box(mesh),
                "paints": {
                    "supports": supports,
                    "seam": seam,
                    "mmu_segmentation": mmu,
                    "fuzzy_skin": fuzzy,
                },
                "painted_facets_total": painted,
            }));
        }
        objects.push(json!({
            "index": object_index,
            "name": replace_invalid_utf8(object.name().as_bytes()),
            "volumes": volumes,
        }));
    }
    Ok(json!({
        "sources": sources
            .iter()
            .map(|source| replace_invalid_utf8(source.as_bytes()))
            .collect::<Vec<_>>(),
        "frame": "mesh_local",
        "note": NOTE,
        "objects": objects,
        "summary": {
            "objects": project.objects().len(),
            "volumes": total_volumes,
            "volumes_with_paint": total_painted_volumes,
            "painted_facets_total": total_painted_facets,
        },
    }))
}

fn paint_owned_layer(
    mesh: &ProjectMesh,
    annotation: &FacetsAnnotation,
    states: &[(u8, String)],
) -> Result<(Value, usize), SliceError> {
    let borrowed: Vec<(u8, &str)> = states
        .iter()
        .map(|(state, label)| (*state, label.as_str()))
        .collect();
    paint_layer(mesh, annotation, &borrowed)
}

/// One paint layer (`inspect_layer`, PaintCLI.cpp:83-99). Returns the layer
/// document and its painted facet total across states.
fn paint_layer(
    mesh: &ProjectMesh,
    annotation: &FacetsAnnotation,
    states: &[(u8, &str)],
) -> Result<(Value, usize), SliceError> {
    if annotation.mapping.is_empty() {
        return Ok((json!({ "empty": true }), 0));
    }
    let selector = FacetSelector::deserialize(mesh, annotation)?;
    let mut entries = Vec::new();
    let mut painted = 0usize;
    for &(state, label) in states {
        let selected = selector.strict_facets(state);
        if selected.triangles.is_empty() {
            continue;
        }
        painted += selected.triangles.len();
        entries.push(state_entry(label, &selected.vertices, &selected.triangles));
    }
    let empty = entries.is_empty();
    Ok((json!({ "empty": empty, "states": entries }), painted))
}

/// One state row (`state_entry`, PaintCLI.cpp:70-77): strict facets, area
/// summed from the float vertices, bbox over referenced vertices only.
fn state_entry(label: &str, vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> Value {
    let mut area = 0.0f64;
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for triangle in triangles {
        let [a, b, c] = triangle.map(|index| vertices[index as usize]);
        for vertex in [a, b, c] {
            for axis in 0..3 {
                let value = f64::from(vertex[axis]);
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        area += 0.5 * f64::from(triangle_area_normal(&a, &b, &c));
    }
    json!({
        "state": label,
        "facets": triangles.len(),
        "area_mm2": area,
        "bbox": bounding_box(min, max),
    })
}

/// `0.5 * |(b - a) x (c - a)|` evaluated in float (`its_surface_area`).
fn triangle_area_normal(a: &[f32; 3], b: &[f32; 3], c: &[f32; 3]) -> f32 {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cross = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt()
}

/// Whole-mesh bbox (`bounding_box(its)`), over every mesh vertex cast
/// through float as upstream stores mesh vertices.
fn mesh_bounding_box(mesh: &ProjectMesh) -> Value {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.vertices() {
        let point = [vertex.x, vertex.y, vertex.z];
        for axis in 0..3 {
            let value = f64::from(point[axis] as f32);
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    bounding_box(min, max)
}

fn bounding_box(min: [f64; 3], max: [f64; 3]) -> Value {
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let mut object = Map::new();
    object.insert("min".to_owned(), json!(min));
    object.insert("max".to_owned(), json!(max));
    object.insert("size".to_owned(), json!(size));
    Value::Object(object)
}
