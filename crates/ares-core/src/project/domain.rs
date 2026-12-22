mod archive_import;
pub(crate) mod assembly;
mod auto_orient;
mod cad;
mod cli_transform;
mod clone_object;
mod cut;
mod import_slice;
pub(crate) use archive_import::finish_bambu_import;
mod documents;
mod facet_paint;
mod filament;
mod filament_remap;
mod flushing_volumes;
mod layer_height_profile;
mod mesh;
mod mixed_slot;
mod multipart;
mod placement;
mod repair;
mod shared_mesh;
mod sharing;
mod slot_colour;
mod slot_options;
mod slot_references;
mod slot_view;
mod split;
pub use mesh::ProjectMesh;
pub(crate) use shared_mesh::materialize_meshes;
mod import_scope;
mod instance;
pub(crate) use instance::InstancePvs;
mod instance_copies;
mod instance_split;
mod model_snapshot;
pub(crate) use model_snapshot::ModelSnapshot;
mod object;
mod object_config;
pub(super) mod object_id;
mod plate_selection;
mod plater_edits;
use import_scope::ImportScope;
pub(crate) use plate_selection::{
    CliPlatePlacement, compute_colum_count, plate_dimensions, plate_origin_at,
};
mod preset_refresh;
mod print_info;
mod profile_input;
mod purge_mode;
mod stl_units;
mod volume_offsets;
pub use multipart::CliModel;
pub use stl_units::{ImportedStl, StlUnit};

pub use documents::PlateMetadata;
pub(crate) use documents::{ConfigComposer, ProjectDocuments};
pub(crate) use volume_offsets::normalize_volume_offsets;

use super::{layer_config_ranges::LayerConfigRange, transform::Transform3d};
use crate::{
    ProjectSettings,
    options::{ObjectOptionOverrides, RegionOptionOverrides},
};

pub(crate) use profile_input::SelectedProfile;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3d {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
}

#[derive(Debug)]
pub struct Project {
    models: Vec<ProjectModel>,
    objects: Vec<ProjectObject>,
    plates: Vec<PlateMetadata>,
    settings: ProjectSettings,
    documents: ProjectDocuments,
    import_scope: ImportScope,
    plate_view: bool,
    pub(crate) cli_plate_placement: CliPlatePlacement,
    pub(crate) pending_bed_reduction: Option<([i32; 3], [i32; 3])>,
    pub(crate) merged_saved_first: bool,
    pub(crate) merged_saved_plate_size: Option<[i32; 3]>,
    pub(crate) import_skipped_ids: u32,
    pub(in crate::project) unsupported_cut_information: bool,
    /// Selected plate's grid origin in project-global space (`PartPlate.cpp:3914-3962`).
    plate_origin: (f64, f64),
    pub(in crate::project) plates_custom_gcodes:
        std::collections::BTreeMap<i32, super::plate_custom_gcodes::CustomGCodeInfo>,
    /// `Model::curr_plate_index` (`Model.hpp:1562`): the selected plate's position.
    pub(in crate::project) curr_plate_index: i32,
}

impl Project {
    pub(crate) fn new(
        models: Vec<ProjectModel>,
        objects: Vec<ProjectObject>,
        plates: Vec<PlateMetadata>,
        settings: ProjectSettings,
        documents: ProjectDocuments,
    ) -> Self {
        Self {
            models,
            objects,
            import_scope: if plates.is_empty() {
                ImportScope::Unplated
            } else {
                ImportScope::All
            },
            plates,
            settings,
            documents,
            plate_view: false,
            cli_plate_placement: CliPlatePlacement::Unchanged,
            pending_bed_reduction: None,
            merged_saved_first: false,
            merged_saved_plate_size: None,
            import_skipped_ids: 0,
            unsupported_cut_information: false,
            plate_origin: (0.0, 0.0),
            plates_custom_gcodes: Default::default(),
            curr_plate_index: 0,
        }
    }

    pub fn models(&self) -> &[ProjectModel] {
        &self.models
    }
    pub fn objects(&self) -> &[ProjectObject] {
        &self.objects
    }
    pub fn plates(&self) -> &[PlateMetadata] {
        &self.plates
    }

    pub(crate) fn initialize_plate(&mut self, instances: Vec<[u32; 3]>) {
        self.plates = vec![PlateMetadata::new(1, instances)];
    }

    pub(super) fn set_embedded_settings(
        &mut self,
        raw: super::raw_settings::ProjectSettingsRaw,
        settings: ProjectSettings,
    ) {
        self.documents.project_settings_raw = raw;
        self.settings = settings;
        self.apply_legacy_bbl_wrapping_disable();
    }

    /// `OrcaSlicer.cpp:1792,4287-4290`: a BBL-family 3MF older than 2.2.0
    /// force-disables wrapping detection after presets and CLI overrides.
    pub(crate) fn apply_legacy_bbl_wrapping_disable(&mut self) {
        if !self.documents.bbl_family_3mf {
            return;
        }
        let Some(version) = self.documents.preset_file_version.as_deref() else {
            return;
        };
        if !crate::project::preset_version::older_than(version, (2, 2, 0)) {
            return;
        }
        self.settings.process.gcode.enable_wrapping_detection.0 = false;
        self.documents.project_settings_raw.insert(
            "enable_wrapping_detection".to_owned(),
            crate::project::raw_settings::RawConfigValue::Text("0".to_owned()),
        );
    }

    pub fn settings(&self) -> &ProjectSettings {
        &self.settings
    }

    /// Replacements recorded while loading the embedded 3MF settings, before preset composition or edits.
    pub fn config_substitutions(&self) -> &[crate::ConfigSubstitution] {
        &self.documents.config_substitutions
    }

    pub(crate) fn documents(&self) -> &ProjectDocuments {
        &self.documents
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectModel {
    path: String,
    object_ids: Vec<u32>,
}

impl ProjectModel {
    pub(crate) fn new(path: String, object_ids: Vec<u32>) -> Self {
        Self { path, object_ids }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn object_ids(&self) -> &[u32] {
        &self.object_ids
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectObject {
    source_model_path: String,
    /// Split files this object's components referenced while loading.
    pub(in crate::project) component_model_files: std::collections::BTreeSet<String>,
    id: u32,
    pub(in crate::project) backup_id: Option<i32>,
    pub(in crate::project) cut_identity: Option<super::cut_information::CutIdentity>,
    pub(in crate::project) multi_groove: bool,
    name: String,
    module: String,
    object_overrides: ObjectOptionOverrides,
    region_overrides: RegionOptionOverrides,
    layer_config_ranges: Vec<LayerConfigRange>,
    layer_height_profile: Vec<f64>,
    volumes: Vec<ProjectVolume>,
    instances: Vec<ProjectInstance>,
    import_instances: Vec<ProjectInstance>,
    pub(in crate::project) brim_points: Vec<crate::project::brim_ear_points::BrimPoint>,
    /// The ModelConfig keys the plater set (`Some`) or erased (`None`) since the load.
    pub(crate) config_edits: std::collections::BTreeMap<String, Option<String>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectVolumeType {
    ModelPart,
    NegativeVolume,
    ParameterModifier,
    SupportEnforcer,
    SupportBlocker,
}

// Model.cpp:2924-2935 type strings; stored on the volume beside its
// ParameterModifier type (bbs_3mf.cpp:8343-8347 writes the base type
// as the subtype and the seam type as metadata).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreciseSeamType {
    Center,
    Left,
    Right,
    Enforced,
    Blocked,
    Neutral,
}

impl PreciseSeamType {
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        Some(match value {
            "precise_seam_center" => Self::Center,
            "precise_seam_left" => Self::Left,
            "precise_seam_right" => Self::Right,
            "precise_seam_enforced" => Self::Enforced,
            "precise_seam_blocked" => Self::Blocked,
            "precise_seam_neutral" => Self::Neutral,
            _ => return None,
        })
    }

    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Center => "precise_seam_center",
            Self::Left => "precise_seam_left",
            Self::Right => "precise_seam_right",
            Self::Enforced => "precise_seam_enforced",
            Self::Blocked => "precise_seam_blocked",
            Self::Neutral => "precise_seam_neutral",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectVolume {
    source_model_path: String,
    id: u32,
    mesh: ProjectMesh,
    transform: Transform3d,
    name: String,
    volume_type: ProjectVolumeType,
    precise_seam: Option<PreciseSeamType>,
    pub(in crate::project) cut_connector: Option<super::cut_information::CutConnector>,
    region_overrides: RegionOptionOverrides,
    source_transform: Transform3d,
    mesh_preparation: shared_mesh::MeshPreparation,
    stl_conversion: Option<(StlUnit, [f32; 3])>,
    pub(in crate::project) source_provenance: super::model_settings::SourceProvenance,
}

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
            stl_conversion: None,
            mesh,
            transform,
            name: metadata.0,
            volume_type: metadata.1,
            precise_seam: None,
            cut_connector: None,
            region_overrides: metadata.2,
            source_transform: metadata.3,
            source_provenance: super::model_settings::SourceProvenance::default(),
        }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn source_model_path(&self) -> &str {
        &self.source_model_path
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

    pub(super) fn clear_extruder(&mut self) {
        self.region_overrides.extruder = None;
    }

    /// The original unit if this volume was converted to millimeters.
    pub fn converted_from(&self) -> Option<StlUnit> {
        self.stl_conversion.map(|(unit, _)| unit)
    }

    pub(crate) fn stl_source_offset(&self) -> [f32; 3] {
        self.stl_conversion.map_or_else(
            || {
                let m = self.transform.to_column_major();
                [m[12] as f32, m[13] as f32, m[14] as f32]
            },
            |(_, offset)| offset,
        )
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
        self.mesh_preparation.component = component;
        self.mesh_preparation.key = key;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectInstance {
    object_id: u32,
    instance_id: u32,
    /// Loaded plate identity or the ObjectBase ID allocated by a fresh model import.
    label: instance::InstanceLabel,
    printable: bool,
    auto_drop: bool,
    transform: Transform3d,
    assemble: Option<Box<(Transform3d, [f64; 3])>>,
    /// `ModelInstance::print_volume_state` (`Model.hpp:1430`), `Inside` until the CLI's
    /// `update_print_volume_state` stores it (`Model.hpp:1564`).
    print_volume_state: InstancePvs,
}
