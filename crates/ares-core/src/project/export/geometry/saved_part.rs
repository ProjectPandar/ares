use super::super::super::model_settings::{Metadata, PRECISE_SEAM_CONFIG_PREFIX};
use super::{Mesh, Part};
use crate::{ProjectVolumeType, SliceError};

pub(in crate::project::export) fn saved_part(
    volume: &crate::ProjectVolume,
    full_cli_slice: bool,
    seed_source_offsets: bool,
) -> Result<Part, SliceError> {
    let mut saved = model_part(volume);
    let config_metadata = volume_config_metadata(volume)?;
    // bbs_3mf.cpp:8343-8344,8374-8387 writes every volume type with its
    // explicit source provenance.
    match volume.volume_type() {
        ProjectVolumeType::ModelPart => {
            if seed_source_offsets {
                saved.mesh.source_offset = volume.local_mesh_center_shift();
            }
            saved.apply_loaded_source(&volume.source_provenance);
        }
        ProjectVolumeType::ParameterModifier
        | ProjectVolumeType::NegativeVolume
        | ProjectVolumeType::SupportEnforcer
        | ProjectVolumeType::SupportBlocker => {
            saved.apply_loaded_source(&volume.source_provenance);
            saved.strip_source_directory();
        }
    }
    saved.metadata.extend(config_metadata);
    if full_cli_slice || volume.mesh_stat_reset() {
        saved.mesh_stat = Some(volume.mesh().repair_statistics().clone());
    }
    Ok(saved)
}

/// `bbs_3mf.cpp:8395-8402` writes each volume's own config keys with the
/// typed values re-serialized, in sorted key order; a precise-seam volume's
/// keys are stored dormant, prefixed.
pub(in crate::project::export) fn volume_config_metadata(
    volume: &crate::ProjectVolume,
) -> Result<Vec<Metadata>, SliceError> {
    let mut config = volume.region_overrides().serialized_options()?;
    config.extend(
        volume
            .other_options
            .iter()
            .map(|entry| (entry.key.clone(), entry.value.clone())),
    );
    Ok(config
        .into_iter()
        .map(|(key, value)| Metadata {
            key: if volume.precise_seam().is_some() {
                format!("{PRECISE_SEAM_CONFIG_PREFIX}{key}")
            } else {
                key
            },
            value,
        })
        .collect())
}

pub(in crate::project::export) fn model_part(volume: &crate::ProjectVolume) -> Part {
    Part {
        volume_type: volume.volume_type(),
        mesh: Mesh {
            name: volume.name().to_owned(),
            vertices: volume
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
            triangles: volume
                .mesh()
                .triangles()
                .iter()
                .map(|tri| tri.map(|i| i as usize))
                .collect(),
            // bbs_3mf.cpp:7763-7797 writes each volume's support, seam,
            // colour and fuzzy-skin painting.
            paint_color: volume.mesh().mmu_segmentation_facets.clone(),
            paint_seam: volume.mesh().seam_facets.clone(),
            paint_supports: volume.mesh().supported_facets.clone(),
            paint_fuzzy_skin: volume.mesh().fuzzy_skin_facets.clone(),
            face_properties: volume.mesh().face_properties().to_vec(),
            paint_texture: volume.mesh().texture_displacement_facets.clone(),
            use_f32_vertices: true,
            source_offset: [0.0; 3],
            loaded: None,
        },
        transform: native_transform(volume.transform()),
        matrix: native_transform(volume.transform()).then(volume.source_transform()),
        source_file: String::new(),
        source_object: -1,
        source_volume: -1,
        precise_source_offsets: true,
        metadata: Vec::new(),
        precise_seam: volume.precise_seam(),
        mesh_stat: None,
        emboss_shape: volume.emboss_shape.clone(),
        text_configuration: volume.text_configuration.clone(),
    }
}

/// `bbs_3mf.cpp:5368` composes the component transform with an identity
/// `Transformation`; Eigen's linear multiply turns any non-finite row into NaN.
fn native_transform(transform: crate::Transform3d) -> crate::Transform3d {
    if !transform
        .as_matrix()
        .iter()
        .flatten()
        .any(|value| !value.is_finite())
    {
        return transform;
    }
    let original = *transform.as_matrix();
    let mut rows = *transform.then(crate::Transform3d::IDENTITY).as_matrix();
    for (index, row) in rows.iter_mut().enumerate().take(3) {
        row[3] = original[index][3];
    }
    crate::Transform3d::from_rows(rows)
}
