//! SVG window operations that change the volume transform, type or 3MF metadata.

use crate::SliceError;
use crate::project::ProjectVolumeType;

use super::super::{PlaterSession, emboss_surface};
use super::model::{
    SvgMirrorAxis, SvgVolumeSettings, emboss_shape, parse_svg_data, project_mesh, svg_mesh,
};
use super::settings;

impl PlaterSession {
    /// Moves the SVG along its local Z (`GLGizmoSVG::draw_distance`, `:1870-1925`); the
    /// mesh stays unchanged and the window's snapshot is `SVG move`.
    pub fn set_svg_volume_from_surface(
        &mut self,
        object: usize,
        volume: usize,
        distance: Option<f32>,
    ) -> Result<(), SliceError> {
        let target = self.svg_volume(object, volume)?;
        if !target.is_svg() {
            return Err(SliceError::InvalidInput(
                "the selected volume is not an SVG volume".into(),
            ));
        }
        let current = emboss_surface::distance_to_surface(&self.project, object, volume);
        let delta = f64::from(distance.unwrap_or(0.0)) - f64::from(current.unwrap_or(0.0));
        emboss_surface::move_local_z(&mut self.project, object, volume, delta);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(())
    }

    /// Mirror X/Y (`GLGizmoSVG.cpp:1989-2028`), snapshot `Set Mirror` in the window.
    pub fn mirror_svg_volume(
        &mut self,
        object: usize,
        volume: usize,
        axis: SvgMirrorAxis,
    ) -> Result<bool, SliceError> {
        let (_, _, _) = self.svg_data(object, volume)?;
        let target = self.svg_volume(object, volume)?;
        let transform = target
            .transform()
            .post_mirrored(axis == SvgMirrorAxis::X, axis == SvgMirrorAxis::Y);
        self.project.set_volume_transform(object, volume, transform);
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(true)
    }

    /// `draw_model_type` (`GLGizmoSVG.cpp:2030-2113`): change type, re-emboss on part transition.
    pub fn set_svg_volume_type(
        &mut self,
        object: usize,
        volume: usize,
        new_type: ProjectVolumeType,
    ) -> Result<usize, SliceError> {
        let (data, path, depth) = self.svg_data(object, volume)?;
        let target = self.svg_volume(object, volume)?;
        let old_type = target.volume_type();
        let mut transform = target.transform();
        if let Some(fix) = target.emboss_shape().and_then(|shape| shape.fix_3mf_tr)
            && let Some(inverse) = fix.try_inverse_affine()
        {
            transform = transform.then(inverse);
        }
        let name = target.name().to_owned();
        let existing = target
            .emboss_shape()
            .and_then(|shape| shape.svg_file.as_ref())
            .cloned()
            .ok_or_else(|| SliceError::InvalidInput("Missing SVG file in embossed shape".into()))?;
        let index = self.project.set_svg_volume_type(object, volume, new_type)?;
        let part_changed = (old_type == ProjectVolumeType::ModelPart)
            != (new_type == ProjectVolumeType::ModelPart);
        if part_changed {
            let shape = parse_svg_data(&data, &path, 1.0)?;
            let mesh = svg_mesh(&shape, depth, new_type)?;
            self.project.update_svg_volume(
                object,
                index,
                crate::project::SvgVolumeData {
                    mesh: project_mesh(&mesh),
                    name,
                    emboss_shape: emboss_shape(&shape, depth, existing),
                },
                transform,
            )?;
            self.project
                .ensure_objects_on_bed_allow_negative_z(&[object]);
        }
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(index)
    }

    pub fn svg_volume_settings(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<Option<SvgVolumeSettings>, SliceError> {
        settings::settings(&self.project, object, volume)
    }

    pub fn svg_volume_file(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<Option<Vec<u8>>, SliceError> {
        let target = self.svg_volume(object, volume)?;
        if !target.is_svg() {
            return Ok(None);
        }
        Ok(target
            .emboss_shape()
            .and_then(|shape| shape.svg_file.as_ref())
            .and_then(|svg| svg.file_data.clone()))
    }
}
