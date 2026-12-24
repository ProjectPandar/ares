//! The plater session handle: OrcaSlicer's `Plater` holding a `Model` and
//! its `PartPlateList` (`Plater.cpp`, `PartPlate.cpp`). Every edit and
//! slice runs in `ares_core::PlaterSession`; this adapter converts arguments
//! and results.

use ares_core::{
    ArrangeScope, ArrangeSettings, GenerationMetadata, PlaterSlice, ProfileSliceRequest,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::profiles::{PresetCatalog, ProfileSliceOptions};
use crate::scene::{self, ScenePlate};
use crate::{SceneData, SliceOutput};

mod clipboard;
mod custom_gcodes;
mod filament;
mod flushing_volumes;
mod grouping;
mod sequences;
pub use flushing_volumes::recalculate_flushing_volumes;
mod extruder_switch;
mod import;
mod layer_height;
mod layout;
mod paint;
pub use extruder_switch::process_extruder_switch;
mod nozzle_count;
pub use nozzle_count::{choose_nozzle_count, printer_nozzle_count};
mod purge_mode;
pub use purge_mode::printer_purge_mode;
mod error;
pub(crate) use error::js_error;
mod fill_bed;
mod save;
mod snapshot;
mod step;
mod stl_files;
mod transform;
pub use import::{import_three_mf, import_three_mf_with_catalog};

pub use step::{create_plater_session_from_step, create_plater_session_from_step_with_profiles};
pub use stl_files::{
    create_plater_session_from_stl_files, create_plater_session_from_stl_files_with_profiles,
};

pub use clipboard::PlaterClipboard;
pub use snapshot::PlaterSnapshot;

#[wasm_bindgen]
pub struct PlaterSession {
    session: ares_core::PlaterSession,
    /// The loaded file's name, for preset slicing (`ProfileSliceRequest::filename`).
    filename: String,
}

/// `GLCanvas3D::ArrangeSettings` as the web passes it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SettingsJson {
    distance: f32,
    enable_rotation: bool,
    allow_multi_materials_on_same_plate: bool,
    avoid_extrusion_cali_region: bool,
    align_to_y_axis: bool,
}

impl SettingsJson {
    fn parse(json: &str) -> Result<ArrangeSettings, JsValue> {
        let settings: Self = serde_json::from_str(json).map_err(js_error)?;
        Ok(ArrangeSettings {
            distance: settings.distance,
            enable_rotation: settings.enable_rotation,
            allow_multi_materials_on_same_plate: settings.allow_multi_materials_on_same_plate,
            avoid_extrusion_cali_region: settings.avoid_extrusion_cali_region,
            align_to_y_axis: settings.align_to_y_axis,
        })
    }

    fn json(settings: ArrangeSettings) -> String {
        serde_json::to_string(&Self {
            distance: settings.distance,
            enable_rotation: settings.enable_rotation,
            allow_multi_materials_on_same_plate: settings.allow_multi_materials_on_same_plate,
            avoid_extrusion_cali_region: settings.avoid_extrusion_cali_region,
            align_to_y_axis: settings.align_to_y_axis,
        })
        .expect("arrange settings serialize")
    }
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
    Ok(PlaterSession { session, filename })
}

#[wasm_bindgen]
impl PlaterSession {
    /// Loads a 3MF or STEP model with its plates (`PartPlateList::load_from_3mf_structure`).
    #[wasm_bindgen(constructor)]
    pub fn new(input: Vec<u8>, filename: String) -> Result<PlaterSession, JsValue> {
        Self::from_bytes(input, filename).map_err(js_error)
    }

    /// The `loadScene` scene of the edited project, with the session's plates and origins.
    pub fn scene(&self) -> SceneData {
        scene::project_scene_with_plates(
            self.session.project(),
            self.plates(),
            Some(self.session.filament_slots()),
        )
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

    /// Splits one object into its disconnected model components.
    #[wasm_bindgen(js_name = splitToObjects)]
    pub fn split_to_objects(&mut self, object: usize) -> Result<(), JsValue> {
        self.session.split_to_objects(object).map_err(js_error)
    }

    /// Splits one model-part volume into disconnected parts in its owning object.
    #[wasm_bindgen(js_name = splitToParts)]
    pub fn split_to_parts(&mut self, object: usize, volume: usize) -> Result<(), JsValue> {
        self.session
            .split_to_parts(object, volume)
            .map_err(js_error)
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

    /// Slices plate `plate` (1-based; the first when omitted) with the project's presets and `overridesJson` edits, as `sliceProjectPlateProcessed` slices a loaded project.
    /// `onStatus(percent, text)` receives each slicing status (`PrintBase::set_status`).
    #[wasm_bindgen(js_name = sliceProcessed)]
    pub async fn slice_processed(
        &self,
        plate: Option<u32>,
        overrides_json: Option<String>,
        on_status: Option<js_sys::Function>,
    ) -> Result<SliceOutput, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let mut report = on_status.as_ref().map(crate::status::report_to);
        let (collected, mut collect) = crate::warnings::ValidationCollector::new();
        let output = ares_core::slice_plater_plate(
            &self.session,
            PlaterSlice {
                plate,
                overrides: &overrides,
                validate_print: true,
            },
            GenerationMetadata::default(),
            crate::status::context(0, report.as_mut())
                .with_gui_path_conflict_check()
                .with_validation_warning(&mut collect),
        )
        .await
        .map_err(|error| collected.failure(error).js_value())?;
        Ok(SliceOutput::from_processed(output).with_custom_gcodes(&self.custom_gcodes(plate)))
    }

    /// Slices a plate with selected presets; `options.plate` selects the plate. `onStatus(percent, text)` receives each slicing status.
    #[wasm_bindgen(js_name = sliceWithProfilesProcessed)]
    pub async fn slice_with_profiles_processed(
        &self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
        on_status: Option<js_sys::Function>,
    ) -> Result<SliceOutput, JsValue> {
        #[cfg(feature = "panic-probe")]
        crate::panic_probe::panic_probe();
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let mut report = on_status.as_ref().map(crate::status::report_to);
        let overrides = options.overrides();
        let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
            filename: &self.filename,
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        });
        let (collected, mut collect) = crate::warnings::ValidationCollector::new();
        let output = ares_core::slice_plater_with_profiles(
            &self.session,
            request,
            true,
            GenerationMetadata::default(),
            crate::status::context(options.seed, report.as_mut())
                .with_gui_path_conflict_check()
                .with_render_thumbnails(options.render_thumbnails)
                .with_validation_warning(&mut collect),
        )
        .await
        .map_err(|error| collected.failure(error).js_value())?;
        Ok(SliceOutput::from_processed(output)
            .with_custom_gcodes(&self.custom_gcodes(options.plate)))
    }
}

impl PlaterSession {
    /// Native-testable counterpart of `PlaterSession::new`, preserving `filename` for STEP.
    pub fn from_bytes(input: Vec<u8>, filename: String) -> Result<Self, ares_core::SliceError> {
        let session = match ares_core::InputFormat::detect(&input) {
            ares_core::InputFormat::Step => ares_core::PlaterSession::load_step(
                &input,
                &filename,
                ares_core::CadImportOptions::default(),
            )?,
            _ => ares_core::PlaterSession::load(input)?,
        };
        Ok(Self { session, filename })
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
                origin: Some(plate.origin),
                locked: Some(
                    self.session
                        .is_plate_locked(id as usize - 1)
                        .expect("a listed plate"),
                ),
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
            })
            .collect()
    }
}
