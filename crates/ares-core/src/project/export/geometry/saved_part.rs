use super::super::super::model_settings::{Metadata, PRECISE_SEAM_CONFIG_PREFIX};
use super::{Mesh, Part, deferred};
use crate::SliceError;

pub(in crate::project::export) fn saved_part(
    volume: &crate::ProjectVolume,
    options: &[Metadata],
    full_cli_slice: bool,
    seed_source_offsets: bool,
) -> Result<Part, SliceError> {
    // bbs_3mf.cpp:8343-8344 writes every volume's own type on the unsliced
    // route; the sliced route admits the same volumes, support blockers
    // included (saved-sliced support-blocker slice).
    let non_ordinary_admitted = matches!(
        volume.volume_type(),
        crate::ProjectVolumeType::ParameterModifier
            | crate::ProjectVolumeType::NegativeVolume
            | crate::ProjectVolumeType::SupportEnforcer
            | crate::ProjectVolumeType::SupportBlocker
    );
    if volume.volume_type() != crate::ProjectVolumeType::ModelPart && !non_ordinary_admitted {
        return Err(deferred("expected ordinary model parts"));
    }
    let mut saved = model_part(volume);
    let config_metadata = volume_config_metadata(volume, options)?;
    // bbs_3mf.cpp:7781-7786: the writer emits the volume's mmu
    // segmentation facets as paint_color.
    saved.mesh.paint_color = volume.mesh().mmu_segmentation_facets.clone();
    // bbs_3mf.cpp:7772-7777: the writer emits the volume's seam facets
    // as paint_seam.
    saved.mesh.paint_seam = volume.mesh().seam_facets.clone();
    // bbs_3mf.cpp:7790-7797: the writer emits the volume's fuzzy skin
    // facets as paint_fuzzy_skin.
    saved.mesh.paint_fuzzy_skin = volume.mesh().fuzzy_skin_facets.clone();
    if non_ordinary_admitted {
        // bbs_3mf.cpp:8374-8387 writes explicit sources for every volume type.
        saved.apply_loaded_source(&volume.source_provenance);
        saved.strip_source_directory();
        saved.metadata.extend(config_metadata);
        if full_cli_slice {
            saved.mesh_stat = Some(volume.mesh().repair_statistics().clone());
        }
        return Ok(saved);
    }
    let source = &volume.source_provenance;
    if seed_source_offsets {
        saved.mesh.source_offset = volume.local_mesh_center_shift();
    }
    saved.apply_loaded_source(source);
    saved.metadata.extend(config_metadata);
    if full_cli_slice {
        saved.mesh_stat = Some(volume.mesh().repair_statistics().clone());
    }
    Ok(saved)
}

/// `bbs_3mf.cpp:8395-8402` writes each volume's own config keys with the
/// typed values re-serialized, in sorted key order; a precise-seam volume's
/// keys are stored dormant, prefixed.
pub(in crate::project::export) fn volume_config_metadata(
    volume: &crate::ProjectVolume,
    options: &[Metadata],
) -> Result<Vec<Metadata>, SliceError> {
    let mut config = volume.region_overrides().serialized_options()?;
    // The load erases an only part's extruder (bbs_3mf.cpp:2389-2401), so its
    // typed value alone decides.
    for entry in options.iter().filter(|entry| entry.key != "extruder") {
        config
            .entry(entry.key.clone())
            .or_insert_with(|| entry.value.clone());
    }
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
            use_f32_vertices: true,
            source_offset: [0.0; 3],
        },
        transform: volume.transform(),
        matrix: volume.transform().then(volume.source_transform()),
        source_file: String::new(),
        source_object: -1,
        source_volume: -1,
        precise_source_offsets: false,
        metadata: Vec::new(),
        precise_seam: volume.precise_seam(),
        mesh_stat: None,
        emboss_shape: volume.emboss_shape.clone(),
        text_configuration: volume.text_configuration.clone(),
    }
}
