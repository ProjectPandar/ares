//! Read-only SVG window state and 3MF member path publishing.

use crate::project::{Project, ProjectVolume, SvgFile};
use crate::{Point3d, SliceError};

use super::super::emboss_surface;
use super::model::{SvgVolumeSettings, file_stem, parse_svg_contents, shape_size, warnings};

/// World scale of the volume on X/Y, removing the stored 3MF fix transform like
/// `GLGizmoSVG::calculate_scale` (`:1288-1311`).
pub(super) fn world_scale(project: &Project, object: usize, volume: usize) -> (f64, f64) {
    let item = &project.objects()[object];
    let volume = &item.volumes()[volume];
    let instance = item
        .instances()
        .first()
        .map_or(crate::Transform3d::IDENTITY, |instance| {
            instance.transform()
        });
    let mut to_world = instance.then(volume.transform());
    if let Some(fix) = volume.emboss_shape().and_then(|shape| shape.fix_3mf_tr)
        && let Some(inverse) = fix.try_inverse_affine()
    {
        to_world = to_world.then(inverse);
    }
    let linear = to_world.without_translation();
    let column = |index: usize| {
        let point = linear.transform_point(Point3d::new(
            if index == 0 { 1.0 } else { 0.0 },
            if index == 1 { 1.0 } else { 0.0 },
            0.0,
        ));
        (point.x * point.x + point.y * point.y + point.z * point.z).sqrt()
    };
    let normalize = |value: f64| {
        if (value * value - 1.0).abs() < 1e-6 {
            1.0
        } else {
            value
        }
    };
    (normalize(column(0)), normalize(column(1)))
}

pub(super) fn svg_file(
    volume: &ProjectVolume,
    object: usize,
    volume_index: usize,
) -> Result<&SvgFile, SliceError> {
    if !volume.is_svg() {
        return Err(SliceError::InvalidInput(
            "the selected volume is not an SVG volume".into(),
        ));
    }
    volume
        .emboss_shape()
        .and_then(|shape| shape.svg_file.as_ref())
        .ok_or_else(|| {
            SliceError::InvalidInput(format!(
                "there is no SVG file in volume {volume_index} of object {object}"
            ))
        })
}

pub(super) fn settings(
    project: &Project,
    object: usize,
    volume: usize,
) -> Result<Option<SvgVolumeSettings>, SliceError> {
    let item = project
        .objects()
        .get(object)
        .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
    let target = item.volumes().get(volume).ok_or_else(|| {
        SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
    })?;
    if !target.is_svg() {
        return Ok(None);
    }
    let shape = target
        .emboss_shape()
        .expect("is_svg guarantees emboss shape");
    let svg = shape
        .svg_file
        .as_ref()
        .ok_or_else(|| SliceError::InvalidInput("Missing SVG file in embossed shape".into()))?;
    let data = svg
        .file_data
        .as_deref()
        .ok_or_else(|| SliceError::InvalidInput("Missing data of SVG file".into()))?;
    let (scale_x, scale_y) = world_scale(project, object, volume);
    let tolerance_scale = scale_x.max(scale_y);
    let parsed = parse_svg_contents(data, tolerance_scale)?;
    let (base_width, base_height, shape_points) = shape_size(&parsed);
    Ok(Some(SvgVolumeSettings {
        depth: shape.depth,
        width: base_width * scale_x,
        height: base_height * scale_y,
        scale_x,
        scale_y,
        path: svg.path.clone(),
        path_in_3mf: svg.path_in_3mf.clone(),
        warnings: warnings(&parsed, tolerance_scale),
        shape_points,
        from_surface: emboss_surface::distance_to_surface(project, object, volume),
    }))
}

/// `Plater.cpp:20443-20526`: reuse the member of an identical local path, else a unique
/// `3D/<stem>.svg` / `_2` name. The target volume's old member is ignored.
pub(super) fn unique_member_path(
    project: &Project,
    object: usize,
    volume: usize,
    path: &str,
) -> String {
    let mut used = std::collections::BTreeSet::new();
    for (object_index, item) in project.objects().iter().enumerate() {
        for (volume_index, target) in item.volumes().iter().enumerate() {
            if object_index == object && volume_index == volume {
                continue;
            }
            let Some(svg) = target
                .emboss_shape()
                .and_then(|shape| shape.svg_file.as_ref())
            else {
                continue;
            };
            if svg.path_in_3mf.is_empty() {
                continue;
            }
            if !path.is_empty() && svg.path == path {
                return svg.path_in_3mf.clone();
            }
            used.insert(svg.path_in_3mf.clone());
        }
    }
    let stem = file_stem(path);
    let stem = if stem.is_empty() { "unknown" } else { stem };
    for suffix in 0usize.. {
        let candidate = if suffix == 0 {
            format!("3D/{stem}.svg")
        } else {
            format!("3D/{stem}_{}.svg", suffix + 1)
        };
        if !used.contains(&candidate) {
            return candidate;
        }
    }
    unreachable!("unique SVG member path")
}
