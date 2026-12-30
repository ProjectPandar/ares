use ares_core::{GenerationMetadata, PlaterSlice, ProfileSliceRequest};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};
use crate::SliceOutput;
use crate::profiles::{PresetCatalog, ProfileSliceOptions};

#[wasm_bindgen]
impl PlaterSession {
    /// Slices plate `plate` (1-based; the first when omitted) with the project's presets and
    /// `overridesJson` edits, as `sliceProjectPlateProcessed` slices a loaded project.
    /// `onStatus(percent, text)` receives each slicing status (`PrintBase::set_status`).
    #[wasm_bindgen(js_name = sliceProcessed)]
    pub async fn slice_processed(
        &mut self,
        plate: Option<u32>,
        overrides_json: Option<String>,
        allow_mix_temp: bool,
        on_status: Option<js_sys::Function>,
    ) -> Result<SliceOutput, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let mut report = on_status.as_ref().map(crate::status::report_to);
        let (collected, mut collect) = crate::warnings::ValidationCollector::new();
        let plate_id = plate.unwrap_or_else(|| first_plate_id(&self.session));
        let mut output = ares_core::slice_plater_plate(
            &self.session,
            PlaterSlice {
                plate,
                overrides: &overrides,
                validate_print: true,
            },
            GenerationMetadata::default(),
            crate::status::context(0, report.as_mut())
                .with_gui_path_conflict_check()
                .with_allow_mix_temp(allow_mix_temp)
                .with_validation_warning(&mut collect)
                .with_source_filename(self.filename.clone()),
        )
        .await
        .map_err(|error| collected.failure(error).js_value())?;
        if let Some(snapshot) = ares_core::WindowSliceSnapshot::take_from(&mut output) {
            self.session.store_window_slice(plate_id, snapshot);
        }
        Ok(SliceOutput::from_processed(output).with_custom_gcodes(&self.custom_gcodes(plate)))
    }

    /// Slices a plate with selected presets; `options.plate` selects the plate.
    /// `onStatus(percent, text)` receives each slicing status.
    #[wasm_bindgen(js_name = sliceWithProfilesProcessed)]
    pub async fn slice_with_profiles_processed(
        &mut self,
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
        let plate_id = options
            .plate
            .unwrap_or_else(|| first_plate_id(&self.session));
        let mut output = ares_core::slice_plater_with_profiles(
            &self.session,
            request,
            true,
            GenerationMetadata::default(),
            crate::status::context(options.seed, report.as_mut())
                .with_gui_path_conflict_check()
                .with_render_thumbnails(options.render_thumbnails)
                .with_allow_mix_temp(options.allow_mix_temp)
                .with_validation_warning(&mut collect)
                .with_source_filename(self.filename.clone()),
        )
        .await
        .map_err(|error| collected.failure(error).js_value())?;
        if let Some(snapshot) = ares_core::WindowSliceSnapshot::take_from(&mut output) {
            self.session.store_window_slice(plate_id, snapshot);
        }
        Ok(SliceOutput::from_processed(output)
            .with_custom_gcodes(&self.custom_gcodes(options.plate)))
    }
}

fn first_plate_id(session: &ares_core::PlaterSession) -> u32 {
    session
        .project()
        .plates()
        .first()
        .map_or(1, |plate| plate.id())
}
