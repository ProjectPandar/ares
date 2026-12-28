use std::sync::Arc;

use super::{
    Point3d, Project, ProjectMesh, ProjectVolume, ProjectVolumeType, Transform3d,
    cli_transform::{cli_rotation_delta, cli_scale_factor},
    placement::rotate_volumes_and_recenter,
    shared_mesh::MeshPreparation,
};
use crate::{CliSavedProjectTransform, SliceError, plater::transformation::scale_volume};

/// Original units of a mesh that needs rescaling to millimeters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StlUnit {
    Meters,
    Inches,
}

/// One plain 3MF build-item instance: its placement, print flag and
/// object-wide auto-drop carrier.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlainInstance {
    pub(crate) transform: Transform3d,
    pub(crate) printable: bool,
    pub(crate) auto_drop: bool,
}

impl StlUnit {
    pub(in crate::project) fn infer_from_solid_volume(solid_volume: f32) -> Option<Self> {
        let volume = f64::from(solid_volume);
        if volume < 0.008 {
            Some(Self::Meters)
        } else if volume < 8.0 {
            Some(Self::Inches)
        } else {
            None
        }
    }

    pub(in crate::project) fn infer_from_solid_volumes(solid_volumes: &[f32]) -> Option<Self> {
        if solid_volumes
            .iter()
            .any(|volume| f64::from(*volume) < 0.008)
        {
            Some(Self::Meters)
        } else if solid_volumes.iter().any(|volume| f64::from(*volume) < 8.0) {
            Some(Self::Inches)
        } else {
            None
        }
    }

    /// Whether `convert_from_meters`/`convert_from_imperial_units(true)`
    /// scale an object of this volume: only objects below the mode's
    /// threshold (Model.cpp:1003-1013/:1030-1041, thresholds at
    /// :976/:1016 as encoded by `infer_from_solid_volume`).
    pub(in crate::project) fn scales_volume(self, solid_volume: f32) -> bool {
        match self {
            Self::Meters => Self::infer_from_solid_volume(solid_volume) == Some(Self::Meters),
            Self::Inches => Self::infer_from_solid_volume(solid_volume).is_some(),
        }
    }

    pub(in crate::project) fn millimeter_scale(self) -> f32 {
        match self {
            Self::Meters => 1000.0,
            Self::Inches => 25.4,
        }
    }
}

/// The single volume of a fresh STL import, before placement or profile application.
#[derive(Clone, Debug)]
pub struct ImportedStl {
    pub(super) volume: ProjectVolume,
    pub(super) cli_clone_count: u16,
    pub(super) cli_filament_slot: Option<crate::OrcaInt>,
    solid_volume: Option<f32>,
    cli_source_offset: Option<[f32; 3]>,
    pub(super) instance_transform: Transform3d,
    pub(super) extra_instance_transforms: Vec<Transform3d>,
    pub(super) instance_printable: bool,
    pub(super) instance_auto_drop: bool,
    pub(super) extra_instance_printable: Vec<bool>,
    pub(super) extra_instance_auto_drop: Vec<bool>,
    pub(crate) cli_ensure_on_bed: bool,
    pub(crate) cli_skip_fresh_stl: bool,
}

impl ImportedStl {
    pub fn read(input: &[u8], filename: &str) -> Result<Self, SliceError> {
        let oltp = filename
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("oltp"));
        let (volume, solid_volume) = if oltp {
            super::multipart::stl_oltp_volume(input, filename, 0)?
        } else {
            super::multipart::stl_volume(input, filename, 0)?
        };
        Ok(Self::from_volume(volume, solid_volume))
    }

    pub fn from_obj(input: &[u8], filename: &str) -> Result<Self, SliceError> {
        let volume = crate::project::obj::read(input, filename).map_err(SliceError::model_read)?;
        let vertices: Vec<[f32; 3]> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect();
        let solid_volume =
            crate::its_volume::its_volume(&vertices, volume.mesh().triangles().iter().copied());
        Ok(Self::from_volume(volume, Some(solid_volume)))
    }

    /// Build from an already-parsed model, for callers that parse each
    /// STL once and feed both the export mesh and the orientation model.
    pub(crate) fn from_model(loaded: &crate::stl::LoadedStl, filename: &str) -> Self {
        let volume = super::multipart::stl_model_volume(
            loaded.vertices.clone(),
            loaded.triangles.clone(),
            filename,
            0,
        );
        Self::from_volume(volume, Some(loaded.volume))
    }

    /// Plain-decomposition model (`bbs_3mf.cpp:2337-2358`): the geometry
    /// arrives already centered by the plain load and the volume carries
    /// no offset, so no second centering pass runs.
    pub(crate) fn from_plain_model(
        model: &crate::Model,
        solid_volume: f32,
        filename: &str,
    ) -> Self {
        let (vertices, triangles) = crate::stl::index_vertices(model.triangles());
        let vertices = vertices
            .into_iter()
            .map(|vertex| {
                Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )
            })
            .collect();
        let volume = ProjectVolume::new(
            filename.to_owned(),
            0,
            ProjectMesh::new(vertices, triangles, Vec::new()),
            Transform3d::IDENTITY,
            (
                filename.to_owned(),
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        Self::from_volume(volume, Some(solid_volume))
    }

    pub(super) fn from_volume(volume: ProjectVolume, solid_volume: Option<f32>) -> Self {
        // CLI::run puts the imported instance on the bed before it scales the
        // volume (OrcaSlicer.cpp:1978,4961–4972).
        let instance_transform = volume.on_bed_transform();
        Self {
            volume,
            cli_clone_count: 1,
            cli_filament_slot: None,
            solid_volume,
            cli_source_offset: None,
            instance_transform,
            extra_instance_transforms: Vec::new(),
            instance_printable: true,
            instance_auto_drop: true,
            extra_instance_printable: Vec::new(),
            extra_instance_auto_drop: Vec::new(),
            cli_ensure_on_bed: false,
            cli_skip_fresh_stl: false,
        }
    }

    pub fn volume(&self) -> &ProjectVolume {
        &self.volume
    }

    pub fn source_offset(&self) -> [f32; 3] {
        self.volume.stl_source_offset()
    }

    pub(crate) fn solid_volume(&self) -> Option<f32> {
        self.solid_volume
    }

    pub fn with_cli_source_offset(mut self, offset: [f32; 3]) -> Self {
        self.cli_source_offset = Some(offset);
        self
    }

    pub(crate) fn cli_source_offset(&self) -> Option<[f32; 3]> {
        self.cli_source_offset
    }

    /// `ModelObject::print_info` text for this imported STL volume.
    pub fn print_info_text(&self) -> Result<String, SliceError> {
        super::print_info::raw_mesh_print_info_text(
            self.volume.source_model_path(),
            &[&self.volume],
        )
    }

    /// Set the number of objects from this input in a CLI STL model batch.
    #[must_use]
    pub fn with_cli_clone_count(mut self, count: u16) -> Self {
        self.cli_clone_count = count.max(1);
        self
    }

    pub fn cli_clone_count(&self) -> u16 {
        self.cli_clone_count
    }

    /// Apply the CLI's one-based filament slot to each object from this input.
    #[must_use]
    pub fn with_cli_filament_slot(mut self, slot: Option<i32>) -> Self {
        self.cli_filament_slot = slot.map(crate::OrcaInt);
        self
    }

    /// Request grounding after the CLI slice has oriented and placed the model.
    #[must_use]
    pub fn with_cli_ensure_on_bed(mut self, ensure_on_bed: bool) -> Self {
        self.cli_ensure_on_bed = ensure_on_bed;
        self
    }

    /// Skip fresh STL instances during the CLI plate precheck.
    #[must_use]
    pub fn with_cli_skip_fresh_stl(mut self, skip: bool) -> Self {
        self.cli_skip_fresh_stl = skip;
        self
    }

    /// Plain 3MF decomposition (`bbs_3mf.cpp:2337-2358`): the single
    /// volume is the identity and the instance carries the loaded
    /// placement. Set only by the plain orientation-model helper.
    #[must_use]
    pub fn with_plain_instance(mut self, instance: Transform3d) -> Self {
        self.instance_transform = instance;
        self.instance_printable = true;
        self.instance_auto_drop = true;
        self.extra_instance_transforms.clear();
        self.extra_instance_printable.clear();
        self.extra_instance_auto_drop.clear();
        self
    }

    /// Plain 3MF decomposition with repeated build items: the first
    /// instance is the grounded primary frame and the rest follow in
    /// build-item order.
    pub(crate) fn with_plain_instances(mut self, instances: Vec<PlainInstance>) -> Self {
        let mut instances = instances.into_iter();
        let primary = instances
            .next()
            .expect("plain meshes carry at least one instance");
        self.instance_transform = primary.transform;
        self.instance_printable = primary.printable;
        self.instance_auto_drop = primary.auto_drop;
        let extra: Vec<_> = instances.collect();
        self.extra_instance_transforms = extra.iter().map(|instance| instance.transform).collect();
        self.extra_instance_printable = extra.iter().map(|instance| instance.printable).collect();
        self.extra_instance_auto_drop = extra.iter().map(|instance| instance.auto_drop).collect();
        self
    }

    pub(super) fn ground_transform(&self) -> Transform3d {
        self.instance_transform
    }

    pub(super) fn extra_instance_transforms(&self) -> &[Transform3d] {
        &self.extra_instance_transforms
    }

    pub fn scale_cli_volume(&mut self, ratio: f64) -> Result<(), SliceError> {
        let ratio = cli_scale_factor(ratio)?;
        self.volume.transform = scale_volume(self.volume.transform, ratio);
        self.volume.mesh_preparation.component = self.volume.transform;
        Ok(())
    }

    pub fn apply_cli_transform(
        &mut self,
        transform: CliSavedProjectTransform,
    ) -> Result<(), SliceError> {
        use CliSavedProjectTransform::{ConvertUnit, Ground, RotateX, RotateY, RotateZ, Scale};
        let (axis, degrees) = match transform {
            Scale(ratio) => return self.scale_cli_volume(ratio),
            RotateX(degrees) => (0, degrees),
            RotateY(degrees) => (1, degrees),
            RotateZ(degrees) => (2, degrees),
            Ground(_) => {
                return Err(SliceError::InvalidInput(
                    "ground-face selection is applied by the saved project route".to_owned(),
                ));
            }
            ConvertUnit => {
                return Err(SliceError::InvalidInput(
                    "unit conversion is applied by the saved project route".to_owned(),
                ));
            }
        };
        let delta = cli_rotation_delta(axis, degrees)?;
        rotate_volumes_and_recenter(std::slice::from_mut(&mut self.volume), delta);
        self.volume.mesh_preparation.component = self.volume.transform;
        Ok(())
    }

    pub fn apply_ground_face(&mut self, selection: crate::GroundFace) -> crate::GroundFaceOutcome {
        let mut project = Project::from_cli_stl_models(vec![self.clone()]);
        let outcome = crate::plater::apply_ground_face(&mut project, selection);
        self.instance_transform = project.objects()[0].instances()[0].transform();
        outcome
    }

    /// Infer from solid volume, testing meters first (`Model.cpp:975–1041`).
    pub fn infer_unit(&self) -> Option<StlUnit> {
        if self.volume.stl_conversion.is_some() {
            return None;
        }
        StlUnit::infer_from_solid_volume(self.solid_volume?)
    }

    /// Replace the volume mesh after export repair while keeping the loaded
    /// volume offset and instance grounding (`OrcaSlicer.cpp:5246-5258`).
    pub(crate) fn replace_volume_mesh(&mut self, vertices: &[[f32; 3]], faces: &[[usize; 3]]) {
        let vertices = vertices
            .iter()
            .map(|point| {
                Point3d::new(
                    f64::from(point[0]),
                    f64::from(point[1]),
                    f64::from(point[2]),
                )
            })
            .collect();
        let triangles = faces
            .iter()
            .map(|face| {
                face.map(|index| {
                    u32::try_from(index).expect("STL export mesh vertex index fits in u32")
                })
            })
            .collect();
        self.volume.mesh = ProjectMesh::new(vertices, triangles, Vec::new());
        self.volume.mesh_preparation = MeshPreparation::new(
            &self.volume.mesh,
            self.volume.transform,
            self.volume.id as i32,
        );
    }

    /// Scale the imported mesh and its offset, recording its source unit.
    pub fn convert_to_millimeters(&mut self, unit: StlUnit) {
        assert!(
            self.volume.stl_conversion.is_none(),
            "STL units were already converted"
        );
        let factor = unit.millimeter_scale();
        for vertex in Arc::make_mut(&mut self.volume.mesh.geometry).vertices_mut() {
            *vertex = Point3d::new(
                f64::from(vertex.x as f32 * factor),
                f64::from(vertex.y as f32 * factor),
                f64::from(vertex.z as f32 * factor),
            );
        }
        let matrix = self.volume.transform.to_column_major();
        let offset = Point3d::new(matrix[12], matrix[13], matrix[14]);
        self.volume.stl_conversion = Some((unit, self.volume.stl_source_offset()));
        // Model.cpp:1010-1011,1037-1038 records unit conversion on ModelVolume::source.
        match unit {
            StlUnit::Meters => self.volume.source_provenance.converted_from_meters = true,
            StlUnit::Inches => self.volume.source_provenance.converted_from_inches = true,
        }
        let scale = f64::from(factor);
        self.volume.transform =
            self.volume
                .transform
                .without_translation()
                .pretranslated(Point3d::new(
                    offset.x * scale,
                    offset.y * scale,
                    offset.z * scale,
                ));
        self.volume.mesh_preparation = MeshPreparation::new(
            &self.volume.mesh,
            self.volume.transform,
            self.volume.id as i32,
        );
    }
}
