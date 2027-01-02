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
            texture_displacement_path: None,
            texture_displacement: None,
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

    pub(crate) fn mesh_mut(&mut self) -> &mut ProjectMesh {
        &mut self.mesh
    }

    pub(crate) fn set_baked_mesh(&mut self, mesh: ProjectMesh) {
        self.replace_mesh(mesh);
    }

    pub(crate) fn texture_displacement_mut(
        &mut self,
    ) -> &mut Option<super::super::texture_displacement::TextureDisplacement> {
        &mut self.texture_displacement
    }

    pub(crate) fn texture_displacement(
        &self,
    ) -> Option<&super::super::texture_displacement::TextureDisplacement> {
        self.texture_displacement.as_ref()
    }

    pub(in crate::project) fn take_texture_displacement_path(&mut self) -> Option<String> {
        self.texture_displacement_path.take()
    }

    pub(in crate::project) fn set_texture_displacement(
        &mut self,
        texture: super::super::texture_displacement::TextureDisplacement,
    ) {
        self.texture_displacement = Some(texture);
    }

    pub fn transform(&self) -> Transform3d {
        self.transform
    }
    pub(crate) fn paint_origin(&self) -> Option<Point3d> {
        self.paint_origin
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

    pub fn is_cut_connector(&self) -> bool {
        self.cut_connector.is_some()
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
        if self.source_provenance.converted_from_inches {
            Some(StlUnit::Inches)
        } else if self.source_provenance.converted_from_meters {
            Some(StlUnit::Meters)
        } else {
            self.stl_conversion.map(|(unit, _)| unit)
        }
    }
    pub fn source_transform(&self) -> Transform3d {
        self.source_transform
    }

    pub fn source_offset(&self) -> [f64; 3] {
        match self.source_provenance.offset {
            [Some(x), Some(y), Some(z)] => [x, y, z],
            _ => [0.0, 0.0, 0.0],
        }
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

    pub(crate) fn set_volume_type_for_replace(&mut self, volume_type: ProjectVolumeType) {
        self.volume_type = volume_type;
    }

    pub(crate) fn apply_old_config(&mut self, old: &Self) -> Result<(), crate::SliceError> {
        for (key, value) in old.all_config_tokens()? {
            self.set_option(&key, Some(&value))?;
        }
        Ok(())
    }

    pub(crate) fn set_transform(&mut self, transform: Transform3d) {
        self.transform = transform;
    }

    pub(crate) fn set_source_provenance(
        &mut self,
        filename: &str,
        offset: [f64; 3],
        (object_index, volume_index): (i32, i32),
    ) {
        self.source_provenance.input_file = filename.to_owned();
        self.source_provenance.offset = [Some(offset[0]), Some(offset[1]), Some(offset[2])];
        self.source_provenance.object_index = object_index;
        self.source_provenance.volume_index = volume_index;
    }

    pub(crate) fn mesh_init_shift(&self) -> Point3d {
        self.mesh_preparation.init_shift
    }

    pub(crate) fn mark_converted_from_inches(&mut self) {
        self.source_provenance.converted_from_inches = true;
    }

    pub(crate) fn mark_converted_from_meters(&mut self) {
        self.source_provenance.converted_from_meters = true;
    }

    pub(crate) fn copy_painting_by_triangle(&mut self, old: &Self, triangles: usize) {
        self.mesh.supported_facets = old.mesh.supported_facets.copy_triangles(triangles);
        self.mesh.seam_facets = old.mesh.seam_facets.copy_triangles(triangles);
        self.mesh.mmu_segmentation_facets =
            old.mesh.mmu_segmentation_facets.copy_triangles(triangles);
        self.mesh.fuzzy_skin_facets = old.mesh.fuzzy_skin_facets.copy_triangles(triangles);
    }

    /// Rebinds `mesh_preparation` to this volume's already-normalized live frame and unique id
    /// while preserving `source_shift` (`ModelVolume::Source::mesh_offset`, `Model.cpp:649-670`).
    pub(crate) fn reset_live_mesh_preparation(&mut self) {
        self.mesh_preparation
            .set_geometry(self.mesh.geometry.clone());
        self.mesh_preparation.init_shift = Point3d::new(0.0, 0.0, 0.0);
        self.mesh_preparation.component = self.transform;
        self.mesh_preparation
            .set_geometry(self.mesh.geometry.clone());
        self.mesh_preparation.key = self.id as i32;
    }
}
