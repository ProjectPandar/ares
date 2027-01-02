use ares_core::{
    GenerationMetadata, PlaterSlice, PlaterValidation, ProfileSliceRequest, SlicerContext,
    validate_plater_plate, validate_plater_with_profiles,
};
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
    #[allow(clippy::too_many_arguments)]
    pub async fn slice_processed(
        &mut self,
        plate: Option<u32>,
        overrides_json: Option<String>,
        allow_mix_temp: bool,
        on_status: Option<js_sys::Function>,
        cancel: Option<js_sys::SharedArrayBuffer>,
    ) -> Result<SliceOutput, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let mut report = on_status.as_ref().map(crate::status::report_to);
        let (collected, mut collect) = crate::warnings::ValidationCollector::new();
        let plate_id = plate.unwrap_or_else(|| first_plate_id(&self.session));
        let mut output = ares_core::slice_plater_plate(
            &mut self.session,
            PlaterSlice {
                plate,
                overrides: &overrides,
                validate_print: true,
            },
            GenerationMetadata::default(),
            crate::status::with_cancel(crate::status::context(0, report.as_mut()), cancel)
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
        let (output, preview) = self.slice_output(output);
        if let (Some(previews), Some(preview)) = (&mut self.hand_over, preview) {
            previews.insert(plate_id, preview);
        }
        Ok(output.with_custom_gcodes(&self.custom_gcodes(plate)))
    }

    /// Live validation for plate `plate` (1-based; first when omitted): same validation
    /// preparation as `sliceProcessed`, returned as `{warnings, error?}` JSON.
    #[wasm_bindgen(js_name = validateProcessed)]
    pub async fn validate_processed(
        &self,
        plate: Option<u32>,
        overrides_json: Option<String>,
        allow_mix_temp: Option<bool>,
    ) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let context = SlicerContext::new(0).with_allow_mix_temp(allow_mix_temp.unwrap_or(false));
        let result = validate_plater_plate(
            &self.session,
            PlaterValidation {
                plate,
                overrides: &overrides,
            },
            context,
        )
        .await;
        Ok(crate::warnings::validation_outcome_json(result))
    }

    /// Live validation with selected presets: same profile composition as
    /// `sliceWithProfilesProcessed`, returned as `{warnings, error?}` JSON.
    #[wasm_bindgen(js_name = validateWithProfilesProcessed)]
    pub async fn validate_with_profiles_processed(
        &self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
        allow_mix_temp: Option<bool>,
    ) -> Result<String, JsValue> {
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
            filename: &self.filename,
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        });
        let context = SlicerContext::new(0).with_allow_mix_temp(allow_mix_temp.unwrap_or(false));
        let result = validate_plater_with_profiles(&self.session, request, context).await;
        Ok(crate::warnings::validation_outcome_json(result))
    }

    /// Slices a plate with selected presets; `options.plate` selects the plate.
    /// `onStatus(percent, text)` receives each slicing status.
    #[wasm_bindgen(js_name = sliceWithProfilesProcessed)]
    #[allow(clippy::too_many_arguments)]
    pub async fn slice_with_profiles_processed(
        &mut self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
        on_status: Option<js_sys::Function>,
        cancel: Option<js_sys::SharedArrayBuffer>,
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
            &mut self.session,
            request,
            true,
            GenerationMetadata::default(),
            crate::status::with_cancel(
                crate::status::context(options.seed, report.as_mut()),
                cancel,
            )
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
        let (output, preview) = self.slice_output(output);
        if let (Some(previews), Some(preview)) = (&mut self.hand_over, preview) {
            previews.insert(plate_id, preview);
        }
        Ok(output.with_custom_gcodes(&self.custom_gcodes(options.plate)))
    }
}

impl PlaterSession {
    fn slice_output(
        &self,
        output: ares_core::ProcessedGCode,
    ) -> (SliceOutput, Option<crate::PreviewHandOver>) {
        if self.hand_over.is_some() {
            let (output, preview) = SliceOutput::from_processed_capture(output);
            (output, Some(preview))
        } else {
            (SliceOutput::from_processed(output), None)
        }
    }
}

fn first_plate_id(session: &ares_core::PlaterSession) -> u32 {
    session
        .project()
        .plates()
        .first()
        .map_or(1, |plate| plate.id())
}
