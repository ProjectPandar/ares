//! The plater session handle: OrcaSlicer's `Plater` holding a `Model` and
//! its `PartPlateList` (`Plater.cpp`, `PartPlate.cpp`). Every edit and
//! slice runs in `ares_core::PlaterSession`; this adapter converts arguments
//! and results.

use ares_core::{ArrangeScope, ProfileSliceRequest};
use wasm_bindgen::prelude::*;

use crate::SceneData;
use crate::profiles::{PresetCatalog, ProfileSliceOptions};
use crate::scene::{self, ScenePlate};

mod assemble;
mod brim_ears;
mod calibration;
mod center_of_mass;
mod clipboard;
mod config_rules;
mod custom_gcodes;
mod emboss_svg;
mod emboss_text;
mod filament;
mod flushing_volumes;
mod grouping;
mod imex;
mod print_settings;
mod sequences;
pub use flushing_volumes::recalculate_flushing_volumes;
mod export;
mod extruder_switch;
mod import;
mod layer_height;
pub(crate) mod layer_ranges;
mod layout;
mod measure;
mod menu_commands;
mod mesh_boolean;
mod model_file;
mod paint;
mod pictures;
mod primitives;
mod section;
pub use extruder_switch::process_extruder_switch;
mod nozzle_count;
pub use nozzle_count::{choose_nozzle_count, printer_nozzle_count};
mod object_table;
mod purge_mode;
pub use purge_mode::printer_purge_mode;
mod error;
pub(crate) use error::js_error;
mod fill_bed;
mod fix_model;
mod process_settings;
mod save;
mod settings;
mod simplify;
mod smooth_mesh;
pub(super) use settings::SettingsJson;
mod model_files;
mod slice;
mod snapshot;
mod spiral_vase;
mod split;
mod step;
mod stl_files;
mod texture_import;
mod transform;
mod volume_config;
pub use calibration::create_temperature_calibration_session;
pub use import::{import_three_mf, import_three_mf_with_catalog};

pub use model_files::{
    create_plater_session_from_model_file_with_profiles, create_plater_session_from_model_files,
    create_plater_session_from_model_files_with_profiles,
};
pub use step::{create_plater_session_from_step, create_plater_session_from_step_with_profiles};
pub use stl_files::{
    create_plater_session_empty_with_profiles, create_plater_session_from_stl_files,
    create_plater_session_from_stl_files_with_profiles,
};

pub use center_of_mass::CenterOfMassPrepareData;
pub use clipboard::PlaterClipboard;
pub use snapshot::PlaterSnapshot;

pub(crate) fn parse_hex_color(hex: &str) -> [f32; 4] {
    let clean = hex.strip_prefix('#').unwrap_or(hex);
    let channel = |start: usize| {
        clean
            .get(start..start + 2)
            .and_then(|value| u8::from_str_radix(value, 16).ok())
            .map_or(1.0, |value| f32::from(value) / 255.0)
    };
    [channel(0), channel(2), channel(4), 1.0]
}

#[wasm_bindgen]
pub struct PlaterSession {
    session: ares_core::PlaterSession,
    /// The loaded file's name, for preset slicing (`ProfileSliceRequest::filename`).
    filename: String,
    calibration_edits: Option<ares_core::CalibrationPresetEdits>,
}

/// Loads a model with selected presets into a plater session: an STL lands on the bed centre
/// as on an empty plate when `options.placement` is "center" (`Plater::priv::load_model_objects`).
#[wasm_bindgen(js_name = createPlaterSessionWithProfiles)]
pub fn create_plater_session_with_profiles(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
) -> Result<PlaterSession, JsValue> {
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    });
    let session = crate::poll_ready(ares_core::PlaterSession::load_with_profiles(input, request))
        .map_err(js_error)?
        .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: None,
    })
}

#[wasm_bindgen]
impl PlaterSession {
    /// Loads a 3MF or STEP model with its plates (`PartPlateList::load_from_3mf_structure`).
    #[wasm_bindgen(constructor)]
    pub fn new(input: Vec<u8>, filename: String) -> Result<PlaterSession, JsValue> {
        Self::from_bytes(input, filename).map_err(js_error)
    }

    /// The `loadScene` scene of the edited project, with the session's plates and origins.
    pub fn scene(&self) -> Result<SceneData, JsValue> {
        let format = ares_core::ModelFileFormat::from_filename(&self.filename)
            .map_or("3mf", |format| format.word());
        let plate_rule_values = self.session.plate_rule_values().map_err(js_error)?;
        scene::project_scene_with_plates(
            self.session.project(),
            self.plates(),
            Some(self.session.filament_slots()),
            format,
            plate_rule_values,
        )
        .map_err(js_error)
    }

    /// `Plater::on_config_change`: keep the session and take over the composed presets/drafts.
    /// Returns whether the bed keys changed (the page then refreshes its scene).
    #[wasm_bindgen(js_name = applyConfigChange)]
    pub fn apply_config_change(
        &mut self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
    ) -> Result<bool, JsValue> {
        let options =
            crate::profiles::ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
            filename: &self.filename,
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        });
        self.session.apply_config_change(request).map_err(js_error)
    }

    /// The calibration preset edits of the prepared session, handed out once.
    #[wasm_bindgen(js_name = takeCalibrationEdits)]
    pub fn take_calibration_edits(&mut self) -> Result<String, JsValue> {
        let Some(edits) = self.calibration_edits.take() else {
            return Ok("null".to_owned());
        };
        serde_json::to_string(&edits).map_err(js_error)
    }

    /// The calibration notifications of the last preparation, handed out once.
    #[wasm_bindgen(js_name = takeCalibrationNotices)]
    pub fn take_calibration_notices(&mut self) -> Result<String, JsValue> {
        serde_json::to_string(&self.session.take_calibration_notices()).map_err(js_error)
    }

    /// The installed system vendors (`PresetBundle::vendors`) the arrange job's vendor test reads.
    /// Call it after creating the session and after every change of the installed vendors.
    #[wasm_bindgen(js_name = setInstalledVendors)]
    pub fn set_installed_vendors(&mut self, catalog: &PresetCatalog) {
        self.session.set_installed_vendors(&catalog.handle);
    }

    /// The loaded project's invalid values (`Plater.cpp:9462-9481`) as JSON `{key: message}`.
    #[wasm_bindgen(js_name = invalidValues)]
    pub fn invalid_values(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.session.invalid_values().map_err(js_error)?).map_err(js_error)
    }

    /// "Add plate" (`PartPlateList::create_plate`).
    #[wasm_bindgen(js_name = addPlate)]
    pub fn add_plate(&mut self) -> Result<(), JsValue> {
        self.session.add_plate().map_err(js_error)
    }

    /// "Duplicate Current Plate" (`PartPlateList::duplicate_plate`).
    #[wasm_bindgen(js_name = duplicatePlate)]
    pub fn duplicate_plate(&mut self) -> Result<usize, JsValue> {
        self.session.duplicate_plate().map_err(js_error)
    }

    /// "Add instance" (`Plater::increase_instances`): `num` copies of the object's last instance.
    #[wasm_bindgen(js_name = increaseInstances)]
    pub fn increase_instances(&mut self, object: usize, num: usize) -> Result<(), JsValue> {
        self.session
            .increase_instances(object, num)
            .map_err(js_error)
    }

    /// "Remove instance" (`Plater::decrease_instances`): the object's last `num` instances.
    #[wasm_bindgen(js_name = decreaseInstances)]
    pub fn decrease_instances(&mut self, object: usize, num: usize) -> Result<(), JsValue> {
        self.session
            .decrease_instances(object, num)
            .map_err(js_error)
    }

    /// "Set number of instances" (`Plater::set_number_of_copies`): `num` copies of the object.
    #[wasm_bindgen(js_name = setNumberOfCopies)]
    pub fn set_number_of_copies(&mut self, object: usize, num: usize) -> Result<(), JsValue> {
        self.session
            .set_number_of_copies(object, num)
            .map_err(js_error)
    }

    /// "Delete" with one instance selected (`Plater::remove_selected`): the instance leaves its
    /// object; a lone instance takes the object with it.
    #[wasm_bindgen(js_name = deleteInstance)]
    pub fn delete_instance(&mut self, object: usize, instance: usize) -> Result<(), JsValue> {
        self.session
            .delete_instance(object, instance)
            .map_err(js_error)
    }

    /// The object menu's "Delete" (`Plater::priv::delete_object_from_model`): the object at
    /// `object` leaves the model and its plates.
    #[wasm_bindgen(js_name = deleteObject)]
    pub fn delete_object(&mut self, object: usize) -> Result<(), JsValue> {
        self.session.delete_object(object).map_err(js_error)
    }

    /// The Edit menu's "Delete All" (`Plater::priv::delete_all_objects_from_model`): every object
    /// leaves the model; the plates stay.
    #[wasm_bindgen(js_name = deletePlateObjects)]
    pub fn delete_plate_objects(&mut self) -> Result<(), JsValue> {
        self.session.delete_plate_objects().map_err(js_error)
    }

    #[wasm_bindgen(js_name = deleteAllObjects)]
    pub fn delete_all_objects(&mut self) -> Result<(), JsValue> {
        self.session.delete_all_objects().map_err(js_error)
    }

    /// "Delete plate" (`PartPlateList::delete_plate`); false for the sole plate.
    #[wasm_bindgen(js_name = deletePlate)]
    pub fn delete_plate(&mut self, index: usize) -> bool {
        self.session.delete_plate(index)
    }

    /// "Move plate to the front" (`PartPlateList::move_plate_to_index(index, 0)`): the plate and
    /// its objects, names, locks, settings, custom G-codes and slice snapshots move; plate 0 is current.
    #[wasm_bindgen(js_name = movePlate)]
    pub fn move_plate(&mut self, index: usize) -> Result<bool, JsValue> {
        self.session.move_plate_to_index(index, 0).map_err(js_error)
    }

    /// Selecting a plate (`PartPlateList::select_plate`): the plate at `index` becomes current.
    #[wasm_bindgen(js_name = selectPlate)]
    pub fn select_plate(&mut self, index: usize) -> Result<(), JsValue> {
        self.session.select_plate(index).map_err(js_error)
    }

    /// The plate's lock icon (`PartPlateList::lock_plate`): locks or unlocks the plate at `index`.
    #[wasm_bindgen(js_name = lockPlate)]
    pub fn lock_plate(&mut self, index: usize, locked: bool) -> Result<(), JsValue> {
        self.session.lock_plate(index, locked).map_err(js_error)
    }

    /// `PartPlate::set_imex_mode`: empty or `"primary"` erases the plate's key; anything else stores it.
    #[wasm_bindgen(js_name = setPlateImexMode)]
    pub fn set_plate_imex_mode(&mut self, plate: usize, mode: &str) -> Result<bool, JsValue> {
        self.session
            .set_plate_imex_mode(plate, mode)
            .map_err(js_error)
    }

    /// `PartPlate::set_imex_head_filament_map`: the plate's head -> filament map; entries equal to
    /// the default are erased and an empty map removes the key.
    #[wasm_bindgen(js_name = setPlateImexHeadFilamentMap)]
    pub fn set_plate_imex_head_filament_map(
        &mut self,
        plate: usize,
        map_json: &str,
    ) -> Result<bool, JsValue> {
        let map: std::collections::BTreeMap<i32, i32> =
            serde_json::from_str(map_json).map_err(js_error)?;
        self.session
            .set_plate_imex_head_filament_map(plate, &map)
            .map_err(js_error)
    }

    /// "Arrange" (`ArrangeJob`): every plate, or with `plate` (0-based) that plate alone.
    pub fn arrange(&mut self, plate: Option<usize>, settings_json: &str) -> Result<(), JsValue> {
        let scope = plate.map_or(ArrangeScope::All, ArrangeScope::CurrentPlate);
        self.session
            .arrange(scope, SettingsJson::parse(settings_json)?)
            .map_err(js_error)
    }

    /// The arrange settings after "Reset" (`GLCanvas3D.cpp:6757-6767`), as JSON.
    #[wasm_bindgen(js_name = defaultArrangeSettings)]
    pub fn default_arrange_settings(&self) -> String {
        SettingsJson::json(self.session.default_arrange_settings())
    }

    /// `settingsJson` as the arrange popup leaves them (`GLCanvas3D.cpp:6712-6745`).
    #[wasm_bindgen(js_name = shownArrangeSettings)]
    pub fn shown_arrange_settings(&self, settings_json: &str) -> Result<String, JsValue> {
        let settings = SettingsJson::parse(settings_json)?;
        Ok(SettingsJson::json(
            self.session.shown_arrange_settings(settings),
        ))
    }

    /// Whether the arrange popup offers the extrusion calibration region.
    #[wasm_bindgen(js_name = showsCalibrationRegion)]
    pub fn shows_calibration_region(&self) -> bool {
        self.session.shows_calibration_region()
    }

    /// The app-config postfix of the arrange settings in use, `_fff` or `_fff_seq_print`.
    #[wasm_bindgen(js_name = arrangeSettingsKey)]
    pub fn arrange_settings_key(&self) -> String {
        self.session.arrange_settings_key().to_owned()
    }
}

impl PlaterSession {
    pub(crate) fn from_core(session: ares_core::PlaterSession, filename: String) -> Self {
        Self {
            session,
            filename,
            calibration_edits: None,
        }
    }

    /// Native-testable counterpart of `PlaterSession::new`, preserving `filename` for STEP.
    pub fn from_bytes(input: Vec<u8>, filename: String) -> Result<Self, ares_core::SliceError> {
        let session = if ares_core::uses_model_file(&filename) {
            ares_core::PlaterSession::load_model_file(&input, &filename)?
        } else {
            match ares_core::InputFormat::detect(&input) {
                ares_core::InputFormat::Step => ares_core::PlaterSession::load_step(
                    &input,
                    &filename,
                    ares_core::CadImportOptions::default(),
                )?,
                _ => ares_core::PlaterSession::load(input)?,
            }
        };
        Ok(Self {
            session,
            filename,
            calibration_edits: None,
        })
    }

    /// The custom G-codes of plate `plate` (1-based; the first when omitted), which
    /// `Model::plates_custom_gcodes` keys by plate index.
    fn custom_gcodes(
        &self,
        plate: Option<u32>,
    ) -> Vec<ares_core::gcode_processor::CustomGCodeItem> {
        let index = plate.map_or(0, |plate| plate as i32 - 1);
        self.session
            .project()
            .plates_custom_gcodes()
            .get(&index)
            .map(|info| info.gcodes.clone())
            .unwrap_or_default()
    }

    fn plates(&self) -> Vec<ScenePlate> {
        let objects = self.session.project().objects();
        self.session
            .plates()
            .into_iter()
            .zip(1..)
            .map(|(plate, id)| ScenePlate {
                id,
                name: plate.name.clone(),
                bed_type: plate.bed_type.clone(),
                print_sequence: plate.print_sequence.map(|sequence| match sequence {
                    ares_core::ProcessPrintSequence::ByLayer => "by layer".to_owned(),
                    ares_core::ProcessPrintSequence::ByObject => "by object".to_owned(),
                }),
                origin: Some(plate.origin),
                locked: Some(
                    self.session
                        .is_plate_locked(id as usize - 1)
                        .expect("a listed plate"),
                ),
                has_plate_settings: plate.has_plate_settings,
                // A pair whose instance "Delete" removed names nothing to show.
                instances: plate
                    .instances
                    .iter()
                    .filter_map(|&(object, instance)| {
                        objects[object]
                            .instances()
                            .get(instance)
                            .map(scene::instance_identity)
                    })
                    .collect(),
                outside: plate
                    .outside
                    .iter()
                    .filter_map(|&(object, instance)| {
                        objects[object]
                            .instances()
                            .get(instance)
                            .map(scene::instance_identity)
                    })
                    .collect(),
            })
            .collect()
    }
}
