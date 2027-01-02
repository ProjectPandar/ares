//! The loaded project and plate list, with edits exposed through `PlaterSession::edits`.

use std::collections::{BTreeMap, BTreeSet};

use super::plate_list::{InstanceKey, PlateList};
use super::{CoordinateType, PositionEdit, coordinates, eigen};
use crate::project::SplitPreview;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, SliceError, Transform3d};

mod auto_orient;
mod axis;
pub(super) use axis::check_axis;
mod brim_ears;
mod config_change;
mod edit_state;
mod fix_model;
mod object_info;
pub use fix_model::{FixModelFailure, FixModelReport};
pub use object_info::{ObjectInfoRepair, ObjectInfoReport, ObjectInfoSelection};
mod imex_mode;
pub use imex_mode::{PlateImexGhost, PlateImexModes, PlateImexState, PlateImexZones};
mod import;
pub(super) mod menu_commands;
mod plates;
mod transform;
use super::arrange_job;
mod input;
pub(crate) mod measure;
mod mesh_boolean;
mod model;
pub(super) use input::SessionInput;
pub use mesh_boolean::{
    MESH_BOOLEAN_WARNING, MeshBooleanOperation, MeshBooleanOutcome, MeshBooleanRequest,
};
pub(crate) use model::Model;

mod section_cut;

pub struct PlaterSession {
    pub(super) input: SessionInput,
    import_info: Option<crate::ThreeMfImportInfo>,
    /// Archive name used when reloading the session source (`PartPlate::source_file`).
    pub(super) source_filename: String,
    /// The presets selected when the project opened (`load_config_model`).
    opened_selection: Option<crate::profiles::OpenedSelection>,
    /// Opened published-file report (`Plater.cpp:9519-9530,9656-9690,16204-16330`).
    published_open: Option<crate::PublishedOpenReport>,
    /// Built by the CLI arrange (`arrange_cli_all`): allocated labels are
    /// live identities on its plates (`OrcaSlicer.cpp:5619`).
    pub(super) cli_arrange: bool,
    pub(super) project: Project,
    /// Per-plate slice package data captured at slice time for the window
    /// sliced-file export (`Plater::export_gcode_3mf`).
    pub(super) window_slices: BTreeMap<u32, crate::WindowSliceSnapshot>,
    pub(super) layer_height_brush: Option<crate::project_slice::BrushDraft>,
    pub(super) filament_edits: super::FilamentEdits,
    pub(super) paint_edits: super::PaintEdits,
    /// Live `TriangleSelector` per model part/channel while its painting tool is open
    /// (`GLGizmoPainterBase::update_from_model_object` / `update_model_object`): strokes update the selector and
    /// only `release_paint` serialises it into the annotation.
    pub(super) paint_selectors: super::paint::PaintSelectors,
    pub(super) slot_changes: Vec<super::SlotEdit>,
    /// The slot edits of the opened project's own presets while others are selected.
    pub(super) project_slot_changes: Option<Vec<super::SlotEdit>>,
    /// The Add/Delete/Merge changes applied to the model's and the plates' slot references
    /// (`on_filaments_delete`, `PartPlate::on_filament_deleted`): model state, unlike the slot log.
    pub(super) slot_remaps: Vec<super::SlotChange>,
    pub(super) purge_mode: Option<crate::ProjectPrimeVolumeMode>,
    /// The edited printer's `extruder_nozzle_stats` once the app seeded it.
    pub(super) nozzle_stats: Option<super::nozzle_stats::NozzleStats>,
    pub(super) next_filament_colour: usize,
    pub(super) plates: PlateList,
    /// `ModelInstance::arrange_order` by `(object_id, instance_id)`; 0 until an arrange.
    pub(super) arrange_orders: BTreeMap<(u32, u32), i32>,
    /// The project config's tower positions (`wipe_tower_x`, `wipe_tower_y`) once an edit set them.
    pub(super) wipe_tower: Option<super::arrange_job::TowerPositions>,
    /// The cut-plane editor frame (`GLGizmoCut3D::m_plane_center` / `m_rotation_m`).
    pub(super) cut_plane: Option<super::cut::CutPlaneEdit>,
    /// `get_current_vendor_type` over the installed vendors (`set_installed_vendors`).
    pub(super) vendor_type: crate::profiles::VendorType,
    /// `PartPlateList::m_current_plate`.
    pub(super) current_plate: usize,
    /// By object id: its instance ids at load; every other instance is an "Add instance" copy.
    pub(super) loaded_instances: BTreeMap<u32, Vec<u32>>,
    /// Object ids whose volumes were replaced or edited in place (split_to_parts,
    /// parts align/distribute); slicing reloads the input, so `edits` must carry
    /// these objects whole.
    pub(super) split_objects: Vec<u32>,
    /// The edited global process config used by the vase setter (including unsaved web edits).
    pub(super) global_process_overrides: crate::ConfigOverrides,
    /// Moved-object spiral-vase notices waiting for the web layer.
    pub(super) spiral_vase_notices: Vec<super::SpiralVaseNotice>,
    /// Prime-tower relocation notices waiting for the next layout snapshot.
    pub(super) tower_move_notices: Vec<TowerMoveNotice>,
    /// Arrange/orient warnings waiting for the next layout snapshot (`BBLPlateInfo`).
    pub(super) plate_info_notices: Vec<String>,
    section_cuts: BTreeMap<(usize, usize, usize), section_cut::SectionVolumeCache>,
    section_boxes: BTreeMap<(usize, usize), section_cut::SectionLocalBox>,
    /// Components computed by the split-to-objects prompt query, reused by the
    /// split that follows when the source object is unchanged.
    pub(super) split_preview: Option<SplitPreview>,
    /// Runtime font registry for text emboss (`EmbossStyleManager` `FontFileWithCache`);
    /// not part of the model snapshot or the 3MF.
    pub(super) text_fonts: BTreeMap<String, crate::emboss::EmbossFont>,
    /// Active `GLGizmoBrimEars` editing cache.
    pub(crate) brim_ears: Option<crate::brim_ears::BrimEarsEdit>,
    pub(crate) brim_ears_prefs: crate::brim_ears::BrimEarsPrefs,
    pub(super) measure: measure::MeasureState,
    /// `ObjectList::m_clipboard` range cache (GUI_ObjectList.cpp:1340-1396).
    pub(super) layer_range_clipboard: Vec<crate::LayerConfigRange>,
    /// Auxiliary archive files carried from the opened project.
    pub(super) auxiliary: Vec<(String, Vec<u8>)>,
    pub(super) center_of_mass: crate::project_slice::center_of_mass::CenterOfMassCache,
    /// `Print::m_calib_params` (`Print.hpp:1588`, `Print.cpp:661-663`): the
    /// execution-local calibration of this session's next slice.
    pub(super) calibration: Option<crate::CalibParams>,
    pub(super) calibration_notices: Vec<String>,
}

/// One plate of the session: its grid origin and instances.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaterPlate {
    pub origin: [f64; 2],
    /// `PartPlate::get_plate_name`: the saved `plater_name`, empty when unset.
    pub name: String,
    /// `(object index, instance index)` pairs.
    pub instances: Vec<(usize, usize)>,
    /// The loaded plate (0-based) this plate is, `None` for an added plate.
    pub source: Option<usize>,
    /// The plate's own `bed_type` metadata, else None (project bed type).
    pub bed_type: Option<String>,
    /// The grouping its dialog set, over the source plate's keys.
    pub grouping: Option<super::PlateGrouping>,
    /// The filament sequences its dialog set, over the source plate's keys.
    pub sequences: Option<super::PlateSequences>,
    /// The plate's own `spiral_mode` key: `Some` owns the key, `None` inherits.
    pub spiral_mode: Option<bool>,
    /// `PartPlate::is_locked` (`bbs_3mf.cpp:8445`).
    pub locked: bool,
    /// `PartPlateList`: plate width, depth and height in millimetres (`m_plate_width`,
    /// `m_plate_depth`, `m_plate_height`).
    pub size: (i32, i32, i32),
    /// The printable area bounding box before the plate offset (`m_shape`).
    pub shape: ([f64; 2], [f64; 2]),
    /// Instances outside the plate (`instance_outside_set`).
    pub outside: Vec<(usize, usize)>,
    /// `PartPlate::has_plate_settings` (`PartPlate.cpp:2734`): bed type, print sequence,
    /// first/other-layers sequences or spiral mode is set on the plate.
    pub has_plate_settings: bool,
    /// `PartPlate::get_imex_mode`: the plate's stored mode (`"primary"` when absent), kept for save.
    pub imex_mode: String,
    /// `PartPlate::get_imex_head_filament_map`: the plate's stored map string, empty when absent.
    pub imex_head_filament_map: String,
}

pub use plates::TowerMoveNotice;

pub(super) fn keys(project: &Project) -> Vec<InstanceKey> {
    project
        .objects()
        .iter()
        .enumerate()
        .flat_map(|(object, item)| {
            (0..item.instances().len()).map(move |instance| (object, instance))
        })
        .collect()
}

impl PlaterSession {
    /// Loads a 3MF project (or STEP CAD model) with its plates.
    pub fn load(input: Vec<u8>) -> Result<Self, SliceError> {
        Self::load_detected(input)
    }

    /// Loads a model with selected presets onto an empty plate, centered on the bed and dropped
    /// when `request.placement` asks (`Plater::priv::load_model_objects`); the composed
    /// `printable_area` sizes the plates.
    pub async fn load_with_profiles<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let mut project = crate::profile_placed_project(&input, request).await?;
        let mut auxiliary = Vec::new();
        match crate::InputFormat::detect(&input) {
            crate::InputFormat::ThreeMf => {
                project.ensure_window_on_bed(false);
                project.seed_missing_part_sources(request.request().filename);
                auxiliary = crate::project::export::archive_auxiliaries(&input)?;
            }
            crate::InputFormat::Step | crate::InputFormat::Stl | crate::InputFormat::Unknown => {
                project.center_window_volumes();
                project.ensure_window_on_bed(false);
            }
        }
        project.make_instance_labels_unique();
        let mut session = Self::with_project(input, project).with_auxiliary(auxiliary);
        session.reload_wipe_tower_positions()?;
        Ok(session)
    }

    pub(super) fn from_source(input: SessionInput, project: Project) -> Self {
        let (size, height) = project.merged_saved_plate_size.map_or_else(
            || {
                (
                    crate::project::plate_dimensions(project.settings()),
                    project.settings().printer.remaining.printable_height.0 as i32,
                )
            },
            |[width, depth, height]| ((width, depth), height),
        );
        let shape = crate::project::plate_bounds::shape(project.settings());
        Self::from_source_with_grid(input, project, size, height, shape)
    }

    pub(super) fn from_source_with_grid(
        input: SessionInput,
        project: Project,
        size: (i32, i32),
        height: i32,
        shape: crate::project::plate_bounds::Shape,
    ) -> Self {
        let mut plates = project
            .plates()
            .iter()
            .map(|plate| {
                plate
                    .instances()
                    .iter()
                    .filter_map(|identity| find_instance(&project, identity[0], identity[1]))
                    .collect::<BTreeSet<_>>()
            })
            .collect::<Vec<_>>();
        // `PartPlateList::init` (`PartPlate.cpp:5979-6007`) and `load_from_3mf_structure`
        // (`PartPlate.cpp:8541-8545`): a 3MF without saved plates keeps the initial empty plate.
        if plates.is_empty() {
            plates.push(BTreeSet::new());
        }
        let mut plates = PlateList::new(plates, size, height, shape);
        let loaded_instances = project
            .objects()
            .iter()
            .map(|object| {
                (
                    object.id(),
                    object
                        .instances()
                        .iter()
                        .map(|instance| instance.instance_id())
                        .collect(),
                )
            })
            .collect();
        // `load_from_3mf_structure` (`PartPlate.cpp:8559`).
        for (index, plate) in plates.plates.iter_mut().enumerate() {
            plate.name = project.plate_name(index).to_owned();
            plate.locked = project.plate_locked(index);
            plate.spiral_mode = project
                .documents()
                .model_settings
                .plates
                .get(index)
                .and_then(|settings| {
                    crate::project::plate_config::own_spiral_mode(&settings.metadata)
                });
            plate.imex_mode = project
                .documents()
                .model_settings
                .plates
                .get(index)
                .and_then(|settings| {
                    crate::project::plate_config::own_imex_mode(&settings.metadata)
                })
                .filter(|mode| !mode.is_empty() && *mode != "primary")
                .map(str::to_owned);
            plate.imex_head_filament_map = project
                .documents()
                .model_settings
                .plates
                .get(index)
                .and_then(|settings| {
                    crate::project::plate_config::own_imex_head_filament_map(&settings.metadata)
                })
                .filter(|map| !map.is_empty())
                .map(str::to_owned);
        }
        Self {
            input,
            import_info: None,
            source_filename: String::new(),
            opened_selection: None,
            published_open: None,
            cli_arrange: false,
            project,
            window_slices: BTreeMap::new(),
            layer_height_brush: None,
            plates,
            arrange_orders: BTreeMap::new(),
            filament_edits: BTreeMap::new(),
            paint_edits: BTreeMap::new(),
            paint_selectors: BTreeMap::new(),
            slot_changes: Vec::new(),
            project_slot_changes: None,
            slot_remaps: Vec::new(),
            purge_mode: None,
            nozzle_stats: None,
            next_filament_colour: 0,
            wipe_tower: None,
            cut_plane: None,
            vendor_type: crate::profiles::VendorType::Unknown,
            current_plate: 0,
            loaded_instances,
            split_objects: Vec::new(),
            global_process_overrides: crate::ConfigOverrides::default(),
            spiral_vase_notices: Vec::new(),
            tower_move_notices: Vec::new(),
            plate_info_notices: Vec::new(),
            section_cuts: BTreeMap::new(),
            section_boxes: BTreeMap::new(),
            split_preview: None,
            text_fonts: BTreeMap::new(),
            brim_ears: None,
            brim_ears_prefs: crate::brim_ears::BrimEarsPrefs::default(),
            measure: measure::MeasureState::default(),
            layer_range_clipboard: Vec::new(),
            auxiliary: Vec::new(),
            center_of_mass: crate::project_slice::center_of_mass::CenterOfMassCache::new(),
            calibration: None,
            calibration_notices: Vec::new(),
        }
    }

    /// The presets selected when a project was opened, or `None` for a non-project session.
    pub fn opened_presets(&self) -> Option<crate::profiles::OpenedPresets> {
        self.opened_selection
            .as_ref()
            .map(crate::profiles::OpenedSelection::presets)
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// `GLVolumeCollection::get_selection_support_normal_z` (`3DScene.cpp:1161-1205`).
    pub fn selection_support_normal_z(&self) -> f64 {
        super::selection_support_normal_z(self.project.settings())
    }

    /// `Plater::priv::load_files` (`Plater.cpp:9462-9481`): the loaded project config's
    /// `DynamicPrintConfig::validate()` (`under_cli` false) map, key to message, which the GUI
    /// shows as a warning while the project loads.
    pub fn invalid_values(&self) -> Result<std::collections::BTreeMap<String, String>, SliceError> {
        self.project
            .settings()
            .loaded_config_errors(&self.project.documents().project_settings_raw, true)
    }

    /// Arrange/orient warnings (`BBLPlateInfo`), taken once by the next layout snapshot.
    pub fn take_plate_info_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.plate_info_notices)
    }

    pub fn instance_transform(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<Transform3d, SliceError> {
        self.check(object, instance)?;
        Ok(self.project.objects()[object].instances()[instance].transform())
    }

    /// Instances outside every plate (`PartPlateList::unprintable_plate`).
    pub fn unprintable_instances(&self) -> Vec<(usize, usize)> {
        self.plates.unprintable.instances.iter().copied().collect()
    }

    /// The "Position" field (`GizmoObjectManipulation::change_position_value`,
    /// `GizmoObjectManipulation.cpp:317-349`): a move by the difference to the
    /// instance offset on `axis`, in `coordinates`.
    pub fn set_instance_position(
        &mut self,
        object: usize,
        instance: usize,
        edit: PositionEdit,
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        coordinates::set_position(self, (object, instance), edit, coordinates)
    }

    pub fn lay_on_face_planes(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<Vec<super::LayOnFacePlane>, SliceError> {
        let instance_matrix = self.instance_transform(object, instance)?;
        Ok(super::lay_on_face_planes(
            &self.project.objects()[object],
            instance_matrix.without_translation(),
        ))
    }

    /// The absolute rotation fields' values in degrees
    /// (`update_settings_value`, `GizmoObjectManipulation.cpp:120-122`).
    pub fn absolute_rotation(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<[f64; 3], SliceError> {
        let transform = self.instance_transform(object, instance)?;
        Ok(eigen::rotation_by_quaternion(transform).map(|radians| {
            let degrees = radians * (180.0 / std::f64::consts::PI);
            if degrees.abs() < 0.001 { 0.0 } else { degrees }
        }))
    }

    /// An absolute rotation field edit (`change_absolute_rotation_value`,
    /// `GizmoObjectManipulation.cpp:370-398`): a world rotation by the change.
    pub fn set_absolute_rotation(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
        degrees: f64,
    ) -> Result<(), SliceError> {
        let axis = check_axis(axis)?;
        if !degrees.is_finite() {
            return Err(SliceError::InvalidInput(
                "rotation angle must be finite".into(),
            ));
        }
        let current = self.absolute_rotation(object, instance)?;
        let mut change = [0.0; 3];
        change[axis] = degrees - current[axis];
        self.rotate_instance(
            object,
            instance,
            change.map(|value| (std::f64::consts::PI / 180.0) * value),
        )
    }

    /// The project config's `wipe_tower_x`/`wipe_tower_y`, one entry per plate as the GUI's
    /// project export writes them: the loaded ones until an edit sets them.
    pub fn tower_positions(&self) -> (Vec<f64>, Vec<f64>) {
        self.wipe_tower.clone().unwrap_or_else(|| {
            let print = &self.project.settings().project.print;
            let values =
                |floats: &crate::OrcaFloats| floats.0.iter().map(|value| value.0).collect();
            (values(&print.wipe_tower_x), values(&print.wipe_tower_y))
        })
    }

    pub(super) fn check(&self, object: usize, instance: usize) -> Result<(), SliceError> {
        self.project
            .objects()
            .get(object)
            .and_then(|item| item.instances().get(instance))
            .map(|_| ())
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("no instance {instance} of object {object}"))
            })
    }
}

fn find_instance(project: &Project, object_id: u32, instance_id: u32) -> Option<InstanceKey> {
    project
        .objects()
        .iter()
        .enumerate()
        .find_map(|(object, item)| {
            (item.id() == object_id)
                .then(|| {
                    item.instances()
                        .iter()
                        .position(|instance| instance.instance_id() == instance_id)
                })
                .flatten()
                .map(|instance| (object, instance))
        })
}
