mod archive_import;
mod assemble;
pub(crate) mod assembly;
mod auto_orient;
mod cad;
mod calibration;
pub(crate) mod calibration_marks;
mod cli_transform;
mod clipboard_object;
mod clone_object;
mod convert_units;
pub use convert_units::ConversionType;
mod cut;
pub(crate) use cut::connector_unit_bounds;
mod import_slice;
mod pressure_advance_calibration;
pub(crate) use archive_import::finish_bambu_import;
mod documents;
mod facet_paint;
mod fix_model;
pub(crate) use fix_model::{FixSelection, ProjectFix};
mod filament;
mod filament_remap;
mod filament_selectors;
mod flushing_volumes;
mod layer_height_profile;
mod menu_commands;
pub(crate) use menu_commands::uses_plate_name;
mod layer_range_clipboard;
mod layer_ranges;
mod mesh;
mod mesh_health;
pub use mesh_health::MeshHealth;
pub(crate) mod mixed_filament;
mod mixed_slot;
mod multipart;
mod paint_channel;
pub(crate) mod painting;
pub(crate) mod placement;
pub(crate) mod process_settings;
mod repair;
pub(crate) mod replace;
mod shared_mesh;
mod sharing;
mod simplify;
mod slot_colour;
mod slot_grow;
mod smooth_mesh;
pub(crate) use slot_grow::{expand_filament_options, grow_opened_project_filaments};
mod slot_options;
mod slot_references;
mod slot_view;
pub(crate) mod split;
pub(crate) mod svg;
pub(crate) mod text;
pub use mesh::ProjectMesh;
pub(crate) use shared_mesh::{center_vertices, materialize_meshes, raw_stl_mesh_vertices};
mod import_scope;
mod instance;
mod instance_labels;
pub(crate) mod model_file;
pub(crate) use instance::InstancePvs;
pub use instance::ProjectInstance;
mod instance_copies;
mod model_snapshot;
pub(crate) use model_snapshot::ModelSnapshot;
mod object;
mod object_config;
pub(super) mod object_id;
mod object_table;
mod plate_selection;
mod plater_edits;
mod point3d;
mod saved_load;
use import_scope::ImportScope;
pub(crate) use plate_selection::{
    CliPlatePlacement, compute_colum_count, plate_dimensions, plate_origin_at,
};
pub use point3d::Point3d;
use saved_load::SavedLoadState;
mod mesh_keys;
mod precise_seam;
pub use precise_seam::PreciseSeamType;
mod preset_refresh;
mod primitive_object;
mod print_info;
mod profile_input;
pub(crate) use profile_input::{MappingOutcome, SavedCliBed};
mod purge_mode;
pub(crate) mod stl_units;
mod volume_config;
mod volume_offsets;
mod volume_type;
mod window_origin;
mod wipe_tower_positions;
mod wrapping;
pub use cli_transform::{CliTransformTarget, apply_cli_transforms};
pub use multipart::{CliModel, CliModelLoad};
pub use stl_units::{ImportedStl, StlUnit};

use super::model_settings::{EmbossShape, TextConfiguration};
use super::transform::Transform3d;
use crate::{ProjectSettings, options::RegionOptionOverrides};
pub use documents::PlateMetadata;
pub(crate) use documents::{
    ConfigComposer, ProjectDocuments, ProjectPreset, ProjectPresetKind, SliceInfoPlate,
};
pub use object::{ProjectModel, ProjectObject};
pub use paint_channel::PaintChannel;
pub(crate) use profile_input::SelectedProfile;
pub(crate) use volume_offsets::normalize_volume_offsets;
pub use wipe_tower_positions::pad_wipe_tower_positions;
#[derive(Clone, Debug)]
pub struct Project {
    models: Vec<ProjectModel>,
    pub(crate) objects: Vec<ProjectObject>,
    plates: Vec<PlateMetadata>,
    settings: ProjectSettings,
    documents: ProjectDocuments,
    import_scope: ImportScope,
    plate_view: bool,
    pub(crate) cli_plate_placement: CliPlatePlacement,
    pub(crate) has_plate_records: bool,
    pub(crate) cli_clearance_changed: bool,
    /// Final CLI copy count decision when repetitions were arranged (`OrcaSlicer.cpp:8130`).
    pub(crate) cli_sliced_count: Option<u32>,
    pub(crate) cli_repetitions_arranged: bool,
    /// Copy IDs allocated by failed repetition arrange attempts (`OrcaSlicer.cpp:6100-6140`).
    pub(crate) cli_arrange_retry_ids: u32,
    /// Saved plate-list reloads after failed repetition arrange attempts (`OrcaSlicer.cpp:6100-6140`).
    pub(crate) cli_arranged_plate_reloads: u32,
    pub(crate) pending_bed_reduction: Option<([i32; 3], [i32; 3])>,
    saved_load: SavedLoadState,
    pub(crate) cli_saved_bed: Option<SavedCliBed>,
    /// `OrcaSlicer.cpp:1638-1640`: the CLI `enable_timelapse` flag, gating smooth-timelapse towers.
    pub(crate) cli_enable_timelapse: bool,
    /// `OrcaSlicer.cpp:1782-1788`: `!config.empty()` before CLI defaults are seeded.
    pub(in crate::project) embedded_config_nonempty: bool,
    /// The load turned off the file's wrapping detection.
    pub(crate) wrapping_removed: bool,
    pub(crate) merged_saved_first: bool,
    pub(crate) merged_saved_plate_size: Option<[i32; 3]>,
    pub(crate) cli_loaded_object_id: u32,
    pub(crate) cli_saved_plate_count: u32,
    pub(crate) cli_plate_records_cleared: bool,
    pub(crate) cli_orient_marks: Option<std::collections::BTreeMap<u32, bool>>,
    pub(crate) cli_repair_id_offset: u32,
    /// Pre-assemble `(obj_idx, inst_idx)` entries retained on the assembled plate so
    /// `duplicate_plate_instances` mirrors `PartPlate::duplicate_all_instance`
    /// (`PartPlate.cpp:4785-4821`).
    pub(in crate::project) cli_assembled_plate_entries: Vec<(usize, usize)>,
    pub(in crate::project) cli_assembled_plate_contained: Vec<bool>,
    pub(crate) import_skipped_ids: Vec<u32>,
    /// Selected plate's grid origin in project-global space (`PartPlate.cpp:3914-3962`).
    plate_origin: (f64, f64),
    pub(in crate::project) plates_custom_gcodes:
        std::collections::BTreeMap<i32, super::plate_custom_gcodes::CustomGCodeInfo>,
    /// `Model::curr_plate_index` (`Model.hpp:1562`): the selected plate's position.
    pub(in crate::project) curr_plate_index: i32,
    /// `PartPlateList::get_curr_plate()->get_index()` (`PartPlate.cpp:6003`, `OrcaSlicer.cpp:5409,5817,8038`).
    pub(in crate::project) partplate_curr_index: u32,
    next_object_id: u32,
    next_volume_id: u32,
    /// `OrcaSlicer.cpp:1674,1936`: positive `--load-filament-ids` of non-BBL inputs.
    pub(in crate::project) cli_used_filaments: std::collections::BTreeSet<i32>,
    /// `OrcaSlicer.cpp:1893,2528-2529`: logical filament count resolved by CLI profile loading.
    pub(in crate::project) cli_filament_count: Option<usize>,
    /// Global values replaced per plate (`OrcaSlicer.cpp:6924-6926`), kept for export (`:8081`).
    cli_plate_replaced: Vec<(String, Option<super::raw_settings::RawConfigValue>)>,
    /// Global `normalize_fdm` report values before plate settings apply (`OrcaSlicer.cpp:6927-6932`).
    cli_report_settings: (f32, i32, f32),
}

impl Project {
    pub(crate) fn new(
        models: Vec<ProjectModel>,
        objects: Vec<ProjectObject>,
        plates: Vec<PlateMetadata>,
        settings: ProjectSettings,
        documents: ProjectDocuments,
    ) -> Self {
        let (next_object_id, next_volume_id) =
            object_id::initial_ids(&models, &objects, &documents);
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
            has_plate_records: false,
            cli_clearance_changed: false,
            cli_sliced_count: None,
            cli_repetitions_arranged: false,
            cli_arrange_retry_ids: 0,
            cli_arranged_plate_reloads: 0,
            pending_bed_reduction: None,
            saved_load: SavedLoadState::default(),
            cli_saved_bed: None,
            cli_enable_timelapse: false,
            embedded_config_nonempty: false,
            wrapping_removed: false,
            merged_saved_first: false,
            merged_saved_plate_size: None,
            cli_loaded_object_id: 0,
            cli_saved_plate_count: 0,
            cli_plate_records_cleared: false,
            cli_orient_marks: None,
            cli_repair_id_offset: 0,
            cli_assembled_plate_entries: Vec::new(),
            cli_assembled_plate_contained: Vec::new(),
            import_skipped_ids: Vec::new(),
            plate_origin: (0.0, 0.0),
            plates_custom_gcodes: Default::default(),
            curr_plate_index: 0,
            partplate_curr_index: 0,
            next_object_id,
            next_volume_id,
            cli_used_filaments: Default::default(),
            cli_filament_count: None,
            cli_plate_replaced: Vec::new(),
            cli_report_settings: (0.0, 0, 0.0),
        }
    }

    pub(crate) fn report_settings(&self) -> (f32, i32, f32) {
        self.cli_report_settings
    }
    /// `OrcaSlicer.cpp:1674,1936`: filaments selected by `--load-filament-ids`.
    pub(crate) fn cli_used_filaments(&self) -> &std::collections::BTreeSet<i32> {
        &self.cli_used_filaments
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

    pub(crate) fn replace_plates(&mut self, plates: Vec<PlateMetadata>) {
        self.plates = plates;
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
    /// Replaces the composed settings after a preset or draft change, keeping the live model,
    /// plates and per-plate documents.
    pub(crate) fn replace_composed_settings(
        &mut self,
        raw: super::raw_settings::ProjectSettingsRaw,
        settings: ProjectSettings,
    ) {
        self.documents.project_settings_raw = raw;
        self.settings = settings;
        self.apply_legacy_bbl_wrapping_disable();
    }

    pub fn settings(&self) -> &ProjectSettings {
        &self.settings
    }

    /// `OrcaSlicer.cpp:1894,3005`: only a BBL-family 3MF loads `upward_compatible_machine`
    /// into `sliced_info.upward_machines`.
    pub fn upward_compatible_machine(&self) -> &[String] {
        if self.documents.bbl_family_3mf {
            &self.settings.printer.remaining.upward_compatible_machine.0
        } else {
            &[]
        }
    }

    /// Replacements recorded while loading the embedded 3MF settings, before preset composition or edits.
    pub fn config_substitutions(&self) -> &[crate::ConfigSubstitution] {
        &self.documents.config_substitutions
    }

    /// Pending CLI bed-size reduction recorded by `recenter_cli_once` (`OrcaSlicer.cpp:4414-4425`).
    pub fn take_pending_bed_reduction(&mut self) -> Option<([i32; 3], [i32; 3])> {
        self.pending_bed_reduction.take()
    }

    pub(crate) fn documents(&self) -> &ProjectDocuments {
        &self.documents
    }

    pub(crate) fn documents_mut(&mut self) -> &mut ProjectDocuments {
        &mut self.documents
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectVolumeType {
    ModelPart,
    NegativeVolume,
    ParameterModifier,
    SupportEnforcer,
    SupportBlocker,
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
    /// Simplify replaced this volume's mesh; its 3MF `mesh_stat` follows the current mesh.
    mesh_stat_reset: bool,
    /// Mesh centre used only to remap cut paintings onto the centred mesh.
    pub(in crate::project) paint_origin: Option<Point3d>,
    stl_conversion: Option<(StlUnit, [f32; 3])>,
    pub(in crate::project) source_provenance: super::model_settings::SourceProvenance,
    /// Known options that `region_overrides` has no field for, as loaded.
    pub(in crate::project) other_options: Vec<super::model_settings::Metadata>,
    pub(in crate::project) emboss_shape: Option<EmbossShape>,
    pub(in crate::project) text_configuration: Option<TextConfiguration>,
    /// The part tab's keys the plater set (`Some`) or erased (`None`) since the load.
    pub(crate) config_edits: std::collections::BTreeMap<String, Option<String>>,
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
            source_provenance: super::model_settings::SourceProvenance::default(),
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

    pub fn source_file(&self) -> &str {
        &self.source_provenance.input_file
    }

    pub fn source_object_index(&self) -> i32 {
        self.source_provenance.object_index
    }

    pub fn source_volume_index(&self) -> i32 {
        self.source_provenance.volume_index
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

    pub fn is_cut_connector(&self) -> bool {
        self.cut_connector.is_some()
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
