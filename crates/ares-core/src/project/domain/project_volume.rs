use super::{
    Point3d, PreciseSeamType, ProjectMesh, ProjectVolume, ProjectVolumeType, RegionOptionOverrides,
    StlUnit, Transform3d, shared_mesh,
};

impl ProjectVolume {
    pub(in crate::project) fn default_name(object_name: &str, ordinal: usize) -> String {
        match ordinal {
            1 => object_name.to_owned(),
            _ => format!("{object_name}_{ordinal}"),
        }
    }

    pub(crate) fn new(
        source_model_path: String,
        id: u32,
        mesh: ProjectMesh,
        transform: Transform3d,
        metadata: (
            String,
            ProjectVolumeType,
            RegionOptionOverrides,
            Transform3d,
        ),
    ) -> Self {
        Self {
            source_model_path,
            id,
            mesh_preparation: shared_mesh::MeshPreparation::new(&mesh, transform, id as i32),
            mesh_stat_reset: false,
            paint_origin: None,
            stl_conversion: None,
            mesh,
            transform,
            name: metadata.0,
            volume_type: metadata.1,
            precise_seam: None,
            cut_connector: None,
            region_overrides: metadata.2,
            source_transform: metadata.3,
            source_provenance: crate::project::model_settings::SourceProvenance::default(),
            other_options: Vec::new(),
            emboss_shape: None,
            text_configuration: None,
            config_edits: std::collections::BTreeMap::new(),
        }
    }
    pub fn id(&self) -> u32 {
        self.id
    }
    pub fn source_model_path(&self) -> &str {
        &self.source_model_path
    }

    pub(in crate::project) fn detach_mesh_geometry(&mut self) {
        std::sync::Arc::make_mut(&mut self.mesh.geometry);
    }

    pub fn mesh(&self) -> &ProjectMesh {
        &self.mesh
    }

    pub fn transform(&self) -> Transform3d {
        self.transform
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn volume_type(&self) -> ProjectVolumeType {
        self.volume_type
    }

    pub fn precise_seam(&self) -> Option<PreciseSeamType> {
        self.precise_seam
    }

    pub(crate) fn set_precise_seam(&mut self, precise_seam: Option<PreciseSeamType>) {
        self.precise_seam = precise_seam;
    }

    pub fn region_overrides(&self) -> &RegionOptionOverrides {
        &self.region_overrides
    }

    pub(in crate::project) fn clear_extruder(&mut self) {
        self.region_overrides.extruder = None;
    }

    /// The original unit if this volume was converted to millimeters.
    pub fn converted_from(&self) -> Option<StlUnit> {
        self.stl_conversion.map(|(unit, _)| unit)
    }
    pub fn source_transform(&self) -> Transform3d {
        self.source_transform
    }
    pub(crate) fn set_mesh_preparation(
        &mut self,
        shift: Point3d,
        component: Transform3d,
        key: i32,
    ) {
        self.mesh_preparation.init_shift = shift;
        self.mesh_preparation.source_shift = shift;
        self.mesh_preparation.component = component;
        self.mesh_preparation.key = key;
    }

    /// Rebinds `mesh_preparation` to this volume's already-normalized live frame and unique id
    /// while preserving `source_shift` (`ModelVolume::Source::mesh_offset`, `Model.cpp:649-670`).
    pub(crate) fn reset_live_mesh_preparation(&mut self) {
        self.mesh_preparation.init_shift = Point3d::new(0.0, 0.0, 0.0);
        self.mesh_preparation.component = self.transform;
        self.mesh_preparation
            .set_geometry(self.mesh.geometry.clone());
        self.mesh_preparation.key = self.id as i32;
    }
}
