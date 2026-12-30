use crate::project::{
    filament_sequence::FilamentSequences, model_settings::ModelSettings,
    raw_settings::ProjectSettingsRaw,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectPresetKind {
    Print,
    Filament,
    Printer,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectPreset {
    pub(crate) kind: ProjectPresetKind,
    pub(crate) name: String,
    pub(crate) bytes: Vec<u8>,
}
impl ProjectPreset {
    pub(crate) fn kind(&self) -> ProjectPresetKind {
        self.kind
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlateMetadata {
    id: u32,
    instances: Vec<[u32; 3]>,
    pub(super) assembly_settings: ProjectSettingsRaw,
}

impl PlateMetadata {
    pub(crate) fn new(id: u32, instances: Vec<[u32; 3]>) -> Self {
        Self::new_with_assembly_settings(id, instances, ProjectSettingsRaw::default())
    }

    pub(super) fn new_with_assembly_settings(
        id: u32,
        instances: Vec<[u32; 3]>,
        assembly_settings: ProjectSettingsRaw,
    ) -> Self {
        Self {
            id,
            instances,
            assembly_settings,
        }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn instances(&self) -> &[[u32; 3]] {
        &self.instances
    }
}

impl super::Project {
    /// `bbs_3mf.cpp:4774-4780, 4848-4850, 4968-4976`: a slice-info plate
    /// attaches only by an `index` naming a project plate; the first plate
    /// without one stops the parser, so its and later plates are not read.
    pub(crate) fn slice_info_plate(&self, plate: usize) -> Option<&SliceInfoPlate> {
        let id = self
            .plates
            .get(plate)
            .map_or(plate as i32 + 1, |metadata| metadata.id() as i32);
        self.documents
            .slice_plates
            .iter()
            .take_while(|info| {
                info.index.is_some_and(|index| {
                    self.plates
                        .iter()
                        .any(|metadata| metadata.id() as i32 == index)
                })
            })
            .find(|info| info.index == Some(id))
    }

    pub(crate) fn replace_plate_instances(&mut self, index: usize, instances: Vec<[u32; 3]>) {
        self.plates[index].instances = instances;
    }

    pub(in crate::project) fn set_plate_settings(
        &mut self,
        plates: Vec<crate::project::model_settings::PlateSettings>,
    ) {
        self.documents.model_settings.plates = plates;
    }

    pub(in crate::project) fn set_cli_embedded_config(
        &mut self,
        raw: ProjectSettingsRaw,
        presets: Vec<ProjectPreset>,
        substitutions: Vec<crate::ConfigSubstitution>,
    ) {
        self.documents.embedded_post_process_nonempty =
            crate::project_slice::embedded_post_process_nonempty(&raw);
        self.documents.embedded_process_compatible =
            crate::project_slice::compatibility::reject_incompatible_process(&raw).is_ok();
        self.documents.project_settings_raw = raw;
        self.documents.project_presets = presets;
        self.documents.config_substitutions = substitutions;
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SliceInfoPlate {
    pub(crate) index: Option<i32>,
    pub(crate) has_nozzle: bool,
    pub(crate) has_valid_filament_info: bool,
    pub(crate) filament_count: usize,
}

impl SliceInfoPlate {
    pub(crate) fn requires_fallback(&self) -> bool {
        !self.has_nozzle && !self.has_valid_filament_info
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ProjectDocuments {
    pub model_settings: ModelSettings,
    /// Raw `Metadata/project_settings.config` key/values, used to drive the
    /// config block key set (`GCode::append_full_config`).
    pub project_settings_raw: ProjectSettingsRaw,
    /// Whether the embedded `project_settings.config` carried a nonempty
    /// `post_process` before any CLI override merged into the raw settings
    /// (the `OrcaSlicer.cpp:1800-1809` gate predicate, captured at load so
    /// later merged-raw validation reads the imported config only).
    pub embedded_post_process_nonempty: bool,
    /// Whether the embedded `print_compatible_printers` list accepted the
    /// embedded printer system name before CLI overrides merged into the raw
    /// settings (`OrcaSlicer.cpp:1820-1895,2955-2967`; `:4168` applies
    /// `m_extra_config` later).
    pub embedded_process_compatible: bool,
    pub config_substitutions: Vec<crate::ConfigSubstitution>,
    pub filament_sequences: FilamentSequences,
    pub has_painted_layer_height_profile: bool,
    /// BambuStudio-family 3mf (`is_bbl_3mf`, `bbs_3mf.cpp:3945-3957`): the
    /// model's `Application` metadata starts with `BambuStudio-` or
    /// `OrcaSlicer-`.
    pub bbl_family_3mf: bool,
    /// `CLI::run`'s `is_bbl_3mf` after its input loop, which resets the flag before every
    /// positional file (`OrcaSlicer.cpp:1740`): the last input decides it, while
    /// [`Self::bbl_family_3mf`] keeps what this file was.
    pub cli_bbl_3mf: bool,
    pub amf_inches_seen: bool,
    pub preset_file_version: Option<String>,
    /// The opened file's `ModelInfo::metadata_items` (bbs_3mf.cpp:1967-1970), which Open Project
    /// keeps (Plater.cpp:9488-9496) and Save Project seeds its model metadata from.
    pub model_metadata: std::collections::BTreeMap<String, String>,
    pub preset_selection: Option<std::sync::Arc<crate::profiles::PresetSelection>>,
    pub config_composer: ConfigComposer,
    /// Project-embedded presets loaded from `Metadata/{process,filament,machine}_settings_*.config`
    /// and the unloaded process preset appended by a machine switch (`OrcaSlicer.cpp:3009-3054`).
    pub project_presets: Vec<ProjectPreset>,
    pub(crate) slice_plates: Vec<SliceInfoPlate>,
}

/// What composed `project_settings_raw`: the CLI run, whose resize creates the absent dirty and
/// inherits groups (OrcaSlicer.cpp:3202-3205), or `PresetBundle::full_fff_config`, which stores
/// only the non-empty ones (PresetBundle.cpp:5823-5841).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConfigComposer {
    CliRun,
    FullFffConfig,
}

impl ProjectDocuments {
    pub(crate) fn project_presets(&self) -> &[ProjectPreset] {
        &self.project_presets
    }

    pub(crate) fn clone_shallow(&self) -> Self {
        Self {
            model_settings: self.model_settings.clone(),
            project_settings_raw: self.project_settings_raw.clone(),
            embedded_post_process_nonempty: self.embedded_post_process_nonempty,
            embedded_process_compatible: self.embedded_process_compatible,
            config_substitutions: self.config_substitutions.clone(),
            filament_sequences: self.filament_sequences.clone(),
            has_painted_layer_height_profile: self.has_painted_layer_height_profile,
            bbl_family_3mf: self.bbl_family_3mf,
            cli_bbl_3mf: self.cli_bbl_3mf,
            amf_inches_seen: self.amf_inches_seen,
            preset_file_version: self.preset_file_version.clone(),
            model_metadata: self.model_metadata.clone(),
            preset_selection: self.preset_selection.clone(),
            config_composer: self.config_composer,
            project_presets: self.project_presets.clone(),
            slice_plates: self.slice_plates.clone(),
        }
    }
}
