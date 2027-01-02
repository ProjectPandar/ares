//! SVG emboss volumes in the plater session (`GLGizmoSVG.cpp`,
//! `EmbossJob.cpp:294-415,1063-1200`): object/part/negative/modifier, edit, change file,
//! save-as/forget, mirror, bake, save/load and undo.

use crate::geometry::{Point, Polygon};
use crate::project::{ProjectMesh, ProjectVolumeType, Transform3d};
use crate::{Point3d, SliceError};

use super::{PlaterSession, selection};

#[path = "emboss_svg/model.rs"]
mod model;
#[path = "emboss_svg/ops.rs"]
mod ops;
#[path = "emboss_svg/settings.rs"]
mod settings;

pub use model::{SvgMirrorAxis, SvgSource, SvgVolumeSettings, SvgVolumeUpdate};
use model::{
    emboss_shape, mesh_bounds, parse_svg_contents, parse_svg_data, project_mesh, svg_file,
    svg_mesh, volume_name,
};
use settings::unique_member_path;

fn ratio_valid(ratio: f64) -> bool {
    ratio.is_finite() && (ratio - 1.0).abs() >= 1e-5 && (1e-4..=1e4).contains(&ratio)
}

fn checked_depth(depth: f64) -> Result<f64, SliceError> {
    if !depth.is_finite() || depth <= 0.0 {
        return Err(SliceError::InvalidInput(
            "SVG depth must be positive".into(),
        ));
    }
    Ok(depth)
}

impl PlaterSession {
    fn svg_volume(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<&crate::project::ProjectVolume, SliceError> {
        self.project
            .objects()
            .get(object)
            .and_then(|item| item.volumes().get(volume))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
            })
    }

    fn svg_data(&self, object: usize, volume: usize) -> Result<(Vec<u8>, String, f64), SliceError> {
        let target = self.svg_volume(object, volume)?;
        let shape = target
            .emboss_shape()
            .filter(|_| target.is_svg())
            .ok_or_else(|| {
                SliceError::InvalidInput("the selected volume is not an SVG volume".into())
            })?;
        let svg = shape
            .svg_file
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("Missing SVG file in embossed shape".into()))?;
        let data = svg
            .file_data
            .clone()
            .ok_or_else(|| SliceError::InvalidInput("Missing data of SVG file".into()))?;
        Ok((data, svg.path.clone(), shape.depth))
    }

    /// Adds a new SVG object centered at `bed_position` (or the current plate centre).
    pub fn add_svg_object(
        &mut self,
        source: SvgSource<'_>,
        bed_position: Option<[f64; 2]>,
    ) -> Result<usize, SliceError> {
        let SvgSource { data, path } = source;
        let shape = parse_svg_data(data, path, 1.0)?;
        let depth = 10.0;
        let mesh = svg_mesh(&shape, depth, ProjectVolumeType::ModelPart)?;
        let (min, max) = mesh_bounds(&mesh);
        let snap = |value: f64| if value.abs() < 1e-5 { 0.0 } else { value };
        let center = Point3d::new(
            snap((min.x + max.x) * 0.5),
            snap((min.y + max.y) * 0.5),
            (min.z + max.z) * 0.5,
        );
        let [origin_x, origin_y] = self.plates.plate_origin(self.current_plate);
        let bed = Polygon::new(
            self.project
                .settings()
                .printer
                .remaining
                .printable_area
                .0
                .iter()
                .map(|point| Point::new((point.x + origin_x) as i64, (point.y + origin_y) as i64))
                .collect(),
        );
        let centroid = bed.centroid();
        let [target_x, target_y] = bed_position
            .filter(|&[x, y]| bed.contains(&Point::new(x as i64, y as i64)))
            .unwrap_or([centroid.x() as f64, centroid.y() as f64]);
        let centered_mesh = ProjectMesh::new(
            mesh.vertices
                .iter()
                .map(|vertex| {
                    Point3d::new(
                        f64::from(vertex[0] - center.x as f32),
                        f64::from(vertex[1] - center.y as f32),
                        f64::from(vertex[2] - center.z as f32),
                    )
                })
                .collect(),
            mesh.indices.clone(),
            Vec::new(),
        );
        let volume_transform = Transform3d::IDENTITY.pretranslated(center);
        let instance_transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
            target_x - center.x,
            target_y - center.y,
            depth * 0.5 - center.z,
        ));
        let path_in_3mf = unique_member_path(&self.project, usize::MAX, usize::MAX, path);
        let svg = svg_file(path, path_in_3mf, data);
        let identify_id = self.next_identify_id();
        let object = self.project.add_svg_object(
            volume_transform,
            instance_transform,
            crate::project::SvgVolumeData {
                mesh: centered_mesh,
                name: volume_name(path),
                emboss_shape: emboss_shape(&shape, depth, svg),
            },
            identify_id,
        )?;
        self.project.ensure_objects_on_bed(&[object]);
        self.notify_instance_update((object, 0), true)?;
        Ok(object)
    }

    /// Adds an SVG volume to an existing object (`volume_type` part/negative/modifier).
    pub fn add_svg_volume(
        &mut self,
        object: usize,
        volume_type: ProjectVolumeType,
        source: SvgSource<'_>,
        transform: Option<Transform3d>,
    ) -> Result<usize, SliceError> {
        let SvgSource { data, path } = source;
        let existing = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if existing.instances().is_empty() {
            return Err(SliceError::InvalidInput(
                "the object has no instance".into(),
            ));
        }
        let shape = parse_svg_data(data, path, 1.0)?;
        let depth = 10.0;
        let mesh = svg_mesh(&shape, depth, volume_type)?;
        let volume_transform = if let Some(transform) = transform {
            transform
        } else {
            let (min, max) = mesh_bounds(&mesh);
            let volume_size = [max.x - min.x, max.y - min.y, max.z - min.z];
            let instance_bb = selection::instance_bounding_box(&self.project, (object, 0));
            let instance_size = [
                instance_bb.1[0] - instance_bb.0[0],
                instance_bb.1[1] - instance_bb.0[1],
                instance_bb.1[2] - instance_bb.0[2],
            ];
            let instance = self.project.objects()[object].instances()[0].transform();
            let no_offset = instance
                .without_translation()
                .try_inverse_affine()
                .ok_or_else(|| {
                    SliceError::InvalidInput("instance transform is not invertible".into())
                })?;
            let offset = Transform3d::IDENTITY.pretranslated(Point3d::new(
                0.0,
                -instance_size[1] * 0.5 - volume_size[1] * 0.5,
                volume_size[2] * 0.5 - instance_size[2] * 0.5,
            ));
            no_offset.then(offset)
        };
        let path_in_3mf = unique_member_path(&self.project, object, usize::MAX, path);
        let svg = svg_file(path, path_in_3mf, data);
        let volume = self.project.add_svg_volume(
            object,
            volume_type,
            volume_transform,
            crate::project::SvgVolumeData {
                mesh: project_mesh(&mesh),
                name: volume_name(path),
                emboss_shape: emboss_shape(&shape, depth, svg),
            },
        )?;
        if volume_type == ProjectVolumeType::ModelPart {
            self.project.ensure_objects_on_bed(&[object]);
        }
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(volume)
    }

    /// Depth and/or width/height edit (`GLGizmoSVG::draw_depth`, `draw_size`).
    pub fn update_svg_volume(
        &mut self,
        object: usize,
        volume: usize,
        update: &SvgVolumeUpdate,
    ) -> Result<bool, SliceError> {
        let depth = checked_depth(update.depth)?;
        let (data, _path, old_depth) = self.svg_data(object, volume)?;
        let current = settings::settings(&self.project, object, volume)?.ok_or_else(|| {
            SliceError::InvalidInput("the selected volume is not an SVG volume".into())
        })?;
        let ratio_x = update
            .width
            .filter(|_| current.width > 0.0)
            .map(|width| width / current.width)
            .filter(|ratio| ratio_valid(*ratio))
            .unwrap_or(1.0);
        let ratio_y = update
            .height
            .filter(|_| current.height > 0.0)
            .map(|height| height / current.height)
            .filter(|ratio| ratio_valid(*ratio))
            .unwrap_or(1.0);
        let changed = (depth - old_depth).abs() > 1e-9 || ratio_x != 1.0 || ratio_y != 1.0;
        if !changed {
            return Ok(false);
        }
        let scale_x = current.scale_x * ratio_x;
        let scale_y = current.scale_y * ratio_y;
        let shape = parse_svg_contents(&data, scale_x.max(scale_y))?;
        let target = self.svg_volume(object, volume)?;
        let volume_type = target.volume_type();
        let mesh = svg_mesh(&shape, depth, volume_type)?;
        let mut transform = target.transform();
        if let Some(fix) = target.emboss_shape().and_then(|shape| shape.fix_3mf_tr)
            && let Some(inverse) = fix.try_inverse_affine()
        {
            transform = transform.then(inverse);
        }
        transform = transform.post_scaled_xy(ratio_x, ratio_y);
        let existing = target
            .emboss_shape()
            .and_then(|shape| shape.svg_file.as_ref())
            .cloned()
            .ok_or_else(|| SliceError::InvalidInput("Missing SVG file in embossed shape".into()))?;
        let svg = if existing.path_in_3mf.is_empty() {
            crate::project::SvgFile {
                path_in_3mf: unique_member_path(&self.project, object, volume, &existing.path),
                ..existing
            }
        } else {
            existing
        };
        self.project.update_svg_volume(
            object,
            volume,
            crate::project::SvgVolumeData {
                mesh: project_mesh(&mesh),
                name: target.name().to_owned(),
                emboss_shape: emboss_shape(&shape, depth, svg),
            },
            transform,
        )?;
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(true)
    }

    /// `Change file…` (`GLGizmoSVG.cpp:1537-1547,1655-1665`): replace bytes, regenerate shapes.
    pub fn change_svg_file(
        &mut self,
        object: usize,
        volume: usize,
        source: SvgSource<'_>,
    ) -> Result<bool, SliceError> {
        let SvgSource { data, path } = source;
        let (_, _, depth) = self.svg_data(object, volume)?;
        let current = settings::settings(&self.project, object, volume)?.ok_or_else(|| {
            SliceError::InvalidInput("the selected volume is not an SVG volume".into())
        })?;
        let scale = current.scale_x.max(current.scale_y);
        let shape = parse_svg_data(data, path, scale)?;
        let target = self.svg_volume(object, volume)?;
        let volume_type = target.volume_type();
        let mesh = svg_mesh(&shape, depth, volume_type)?;
        let mut transform = target.transform();
        if let Some(fix) = target.emboss_shape().and_then(|shape| shape.fix_3mf_tr)
            && let Some(inverse) = fix.try_inverse_affine()
        {
            transform = transform.then(inverse);
        }
        let path_in_3mf = unique_member_path(&self.project, object, volume, path);
        let svg = svg_file(path, path_in_3mf, data);
        let name = target.name().to_owned();
        self.project.update_svg_volume(
            object,
            volume,
            crate::project::SvgVolumeData {
                mesh: project_mesh(&mesh),
                name,
                emboss_shape: emboss_shape(&shape, depth, svg),
            },
            transform,
        )?;
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(true)
    }

    /// `Save as…` (`GLGizmoSVG.cpp:1599-1629`): keep bytes, replace the source name.
    pub fn save_svg_as(
        &mut self,
        object: usize,
        volume: usize,
        path: &str,
    ) -> Result<(), SliceError> {
        let (_, _, _) = self.svg_data(object, volume)?;
        if !path.to_ascii_lowercase().ends_with(".svg") {
            return Err(SliceError::InvalidInput(format!(
                "Filename has to end with \".svg\" but you selected {path}"
            )));
        }
        let path_in_3mf = unique_member_path(&self.project, object, volume, path);
        self.project
            .set_svg_file_path(object, volume, path.to_owned(), path_in_3mf)
    }

    /// `Forget the file path` (`GLGizmoSVG.cpp:1549-1565`): clear only `path`.
    pub fn forget_svg_path(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        let (_, _, _) = self.svg_data(object, volume)?;
        let path_in_3mf = settings::svg_file(self.svg_volume(object, volume)?, object, volume)?
            .path_in_3mf
            .clone();
        self.project
            .set_svg_file_path(object, volume, String::new(), path_in_3mf)
    }

    /// `Bake` (`GLGizmoSVG.cpp:1589-1591`): the mesh stays, the volume stops being SVG.
    pub fn bake_svg_volume(&mut self, object: usize, volume: usize) -> Result<bool, SliceError> {
        let _ = self.svg_volume(object, volume)?;
        let baked = self.project.bake_svg_volume(object, volume)?;
        if baked {
            let id = self.project.objects()[object].id();
            if !self.split_objects.contains(&id) {
                self.split_objects.push(id);
            }
        }
        Ok(baked)
    }
}
