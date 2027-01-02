use crate::{ProjectObject, ProjectVolume, SliceError};

pub(super) fn read_glb_object(bytes: &[u8], leaf: &str) -> Result<ProjectObject, SliceError> {
    let textured = crate::texture_import::load_glb_textured_mesh(bytes)?;
    let mut unique: Vec<[f32; 3]> = Vec::new();
    let mut remap = vec![usize::MAX; textured.vertices.len()];
    for (index, vertex) in textured.vertices.iter().enumerate() {
        remap[index] = match unique.iter().position(|candidate| candidate == vertex) {
            Some(position) => position,
            None => {
                unique.push(*vertex);
                unique.len() - 1
            }
        };
    }
    let triangles: Vec<[u32; 3]> = textured
        .indices
        .iter()
        .map(|face| {
            [
                remap[face[0] as usize] as u32,
                remap[face[1] as usize] as u32,
                remap[face[2] as usize] as u32,
            ]
        })
        .filter(|face| face[0] != face[1] && face[1] != face[2] && face[2] != face[0])
        .collect();
    let mut volume = ProjectVolume::indexed_model_part(unique, triangles, leaf, 0);
    volume.name = leaf.to_owned();
    Ok(ProjectObject::new(
        leaf.to_owned(),
        1,
        (
            leaf.to_owned(),
            String::new(),
            Default::default(),
            Default::default(),
        ),
        vec![volume],
        Vec::new(),
    ))
}
