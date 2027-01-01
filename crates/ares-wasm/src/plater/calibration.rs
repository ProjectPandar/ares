//! Calibration preparation transport (`Plater::calib_temp`): the browser fetches
//! the selected calibration model and passes its bytes; the core has no file I/O.

use ares_core::{
    CalibMode, CalibParams, FlowRateParams, GuiProfileSliceRequest, ProcessInfillPattern,
    ProfileSliceRequest,
};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

/// `Plater::calib_temp` (`Plater.cpp:17395-17730`): a fresh project from the selected
/// presets with the temperature calibration model prepared and its active
/// calibration parameters kept on the session for the following slices.
#[derive(serde::Deserialize)]
struct TemperatureCalibrationRequest {
    selection_json: String,
    options_json: String,
    start: f64,
    end: f64,
    resize: bool,
    test_model: i32,
}

#[wasm_bindgen(js_name = createTemperatureCalibrationSession)]
pub fn create_temperature_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let TemperatureCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        resize,
        test_model,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let params = CalibParams {
        mode: CalibMode::TempTower,
        start,
        end,
        nozzle_based_resize: resize,
        test_model,
        ..CalibParams::default()
    };
    let (session, calibration_edits) = crate::poll_ready(
        ares_core::PlaterSession::calibrate_temperature(input, request, params),
    )
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

#[derive(serde::Deserialize)]
struct PressureAdvanceCalibrationRequest {
    selection_json: String,
    options_json: String,
    start: f64,
    end: f64,
    step: f64,
    mode: String,
    print_numbers: bool,
    #[serde(default)]
    accelerations: Vec<f64>,
    #[serde(default)]
    speeds: Vec<f64>,
}

/// `Plater::calib_pa` (`Plater.cpp:16902-17262`) PA Tower method: prepared
/// pressure-advance tower bytes with active calibration parameters.
#[wasm_bindgen(js_name = createPressureAdvanceCalibrationSession)]
pub fn create_pressure_advance_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let PressureAdvanceCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        step,
        mode,
        print_numbers,
        accelerations,
        speeds,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let mode = match mode.as_str() {
        "tower" => CalibMode::PaTower,
        "line" => CalibMode::PaLine,
        "pattern" => CalibMode::PaPattern,
        _ => {
            return Err(js_error(format!(
                "unknown pressure advance calibration method: {mode}"
            )));
        }
    };
    let params = CalibParams {
        mode,
        start,
        end,
        step,
        print_numbers,
        accelerations,
        speeds,
        ..CalibParams::default()
    };
    let (session, calibration_edits) = crate::poll_ready(
        ares_core::PlaterSession::calibrate_pressure_advance(input, request, params),
    )
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

#[derive(serde::Deserialize)]
struct FlowRateCalibrationRequest {
    selection_json: String,
    options_json: String,
    linear: bool,
    pass: i32,
    pattern: String,
}

/// `Plater::calib_flowrate` (`Plater.cpp:17270-17434`): the four flow-rate
/// models are loaded by the browser and prepared with the dialog's mode/pass.
#[wasm_bindgen(js_name = createFlowRateCalibrationSession)]
pub fn create_flow_rate_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let FlowRateCalibrationRequest {
        selection_json,
        options_json,
        linear,
        pass,
        pattern,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let pattern = match pattern.as_str() {
        "archimedean" => ProcessInfillPattern::ArchimedeanChords,
        "monotonic" => ProcessInfillPattern::Monotonic,
        _ => {
            return Err(js_error(format!(
                "unknown flow rate calibration pattern: {pattern}"
            )));
        }
    };
    let (session, calibration_edits) =
        crate::poll_ready(ares_core::PlaterSession::calibrate_flow_rate(
            input,
            request,
            FlowRateParams {
                linear,
                pass,
                pattern,
            },
        ))
        .map_err(js_error)?
        .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

#[derive(serde::Deserialize)]
struct RetractionCalibrationRequest {
    selection_json: String,
    options_json: String,
    start: f64,
    end: f64,
    step: f64,
}

/// `Plater::calib_retraction` (`Plater.cpp:17823-17884`).
#[wasm_bindgen(js_name = createRetractionCalibrationSession)]
pub fn create_retraction_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let RetractionCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        step,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let params = CalibParams {
        mode: CalibMode::RetractionTower,
        start,
        end,
        step,
        ..CalibParams::default()
    };
    let (session, calibration_edits) = crate::poll_ready(
        ares_core::PlaterSession::calibrate_retraction(input, request, params),
    )
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

#[derive(serde::Deserialize)]
struct MaxFlowCalibrationRequest {
    selection_json: String,
    options_json: String,
    start: f64,
    end: f64,
    step: f64,
}

/// `Plater::calib_max_vol_speed` (`Plater.cpp:17741-17821`).
#[wasm_bindgen(js_name = createMaxFlowCalibrationSession)]
pub fn create_max_flow_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let MaxFlowCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        step,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let params = CalibParams {
        mode: CalibMode::VolSpeedTower,
        start,
        end,
        step,
        ..CalibParams::default()
    };
    let (session, calibration_edits) = crate::poll_ready(
        ares_core::PlaterSession::calibrate_max_flow(input, request, params),
    )
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

#[derive(serde::Deserialize)]
struct VfaCalibrationRequest {
    selection_json: String,
    options_json: String,
    start: f64,
    end: f64,
    step: f64,
    #[serde(default)]
    vfa_layer_height: f64,
    #[serde(default = "default_vfa_resize")]
    resize: bool,
}

fn default_vfa_resize() -> bool {
    true
}

/// `Plater::calib_VFA` (`Plater.cpp:17886-17968`).
#[wasm_bindgen(js_name = createVfaCalibrationSession)]
pub fn create_vfa_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let VfaCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        step,
        vfa_layer_height,
        resize,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let params = CalibParams {
        mode: CalibMode::VfaTower,
        start,
        end,
        step,
        vfa_layer_height,
        nozzle_based_resize: resize,
        ..CalibParams::default()
    };
    let (session, calibration_edits) = crate::poll_ready(ares_core::PlaterSession::calibrate_vfa(
        input, request, params,
    ))
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

#[derive(serde::Deserialize)]
struct VfaAdjustmentRequest {
    selection_json: String,
    options_json: String,
    start: f64,
    end: f64,
    step: f64,
    resize: bool,
    auto_adjust: bool,
}

/// `VFA_Test_Dlg::on_start` (`calib_dlg.cpp:893-1026`): the layer-height,
/// end-speed or clamped-speed decision with its original message text.
#[wasm_bindgen(js_name = vfaCalibrationAdjustment)]
pub fn vfa_calibration_adjustment(
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<String, JsValue> {
    let VfaAdjustmentRequest {
        selection_json,
        options_json,
        start,
        end,
        step,
        resize,
        auto_adjust,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let adjustment = ares_core::vfa_adjustment(
        &catalog.handle,
        &selection_json,
        &overrides,
        ares_core::VfaDialogParams {
            start,
            end,
            step,
            resize,
            auto_adjust,
        },
    )
    .map_err(js_error)?;
    serde_json::to_string(&adjustment).map_err(js_error)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct InputShapingCalibrationRequest {
    #[serde(rename = "selection_json")]
    selection_json: String,
    #[serde(rename = "options_json")]
    options_json: String,
    start: f64,
    end: f64,
    freq_start_x: f64,
    freq_end_x: f64,
    freq_start_y: f64,
    freq_end_y: f64,
    shaper_type: String,
    test_model: i32,
    damping: bool,
}

/// `Plater::calib_input_shaping_freq` / `calib_input_shaping_damp`
/// (`Plater.cpp:17970-18103`).
#[wasm_bindgen(js_name = createInputShapingCalibrationSession)]
pub fn create_input_shaping_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let InputShapingCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        freq_start_x,
        freq_end_x,
        freq_start_y,
        freq_end_y,
        shaper_type,
        test_model,
        damping,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let params = CalibParams {
        mode: if damping {
            CalibMode::InputShapingDamp
        } else {
            CalibMode::InputShapingFreq
        },
        start,
        end,
        freq_start_x,
        freq_end_x,
        freq_start_y,
        freq_end_y,
        shaper_type,
        test_model,
        ..CalibParams::default()
    };
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let (session, calibration_edits) = crate::poll_ready(
        ares_core::PlaterSession::calibrate_input_shaping(input, request, params),
    )
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

/// `calib_dlg.cpp:85-127,1191-1211`: shaper types, firmware note and the
/// accepted limits for the input shaping dialogs.
#[wasm_bindgen(js_name = inputShapingDialogInfo)]
pub fn input_shaping_dialog_info(flavor: String, damping: bool) -> Result<String, JsValue> {
    let flavor: ares_core::GCodeFlavor = serde_json::from_value(serde_json::Value::String(flavor))
        .map_err(|error| js_error(format!("invalid gcode flavor: {error}")))?;
    let info = ares_core::input_shaping_dialog_info(flavor, damping);
    serde_json::to_string(&info).map_err(js_error)
}

#[derive(serde::Deserialize)]
struct InputShapingValidationRequest {
    damping: bool,
    reprap: bool,
    freq_start_x: Option<f64>,
    freq_end_x: Option<f64>,
    freq_start_y: Option<f64>,
    freq_end_y: Option<f64>,
    start: Option<f64>,
    end: Option<f64>,
}

/// `Input_Shaping_Freq_Test_Dlg::on_start` / `Input_Shaping_Damp_Test_Dlg::on_start`
/// checks and messages (`calib_dlg.cpp:1318-1354,1524-1552`).
#[wasm_bindgen(js_name = validateInputShaping)]
pub fn validate_input_shaping(request_json: String) -> Result<String, JsValue> {
    let request: InputShapingValidationRequest =
        serde_json::from_str(&request_json).map_err(js_error)?;
    let message = ares_core::input_shaping_validation_message(ares_core::InputShapingValidation {
        damping: request.damping,
        reprap: request.reprap,
        freq_start_x: request.freq_start_x,
        freq_end_x: request.freq_end_x,
        freq_start_y: request.freq_start_y,
        freq_end_y: request.freq_end_y,
        start: request.start,
        end: request.end,
    });
    serde_json::to_string(&message).map_err(js_error)
}

/// `Tab.cpp:6649-6684` (`input_shaper_types_for_flavor`): the shaper values
/// for the printer settings page / dialog.
#[wasm_bindgen(js_name = inputShapingTypeValues)]
pub fn input_shaping_type_values(flavor: String, include_disable: bool) -> Result<String, JsValue> {
    let flavor: ares_core::GCodeFlavor = serde_json::from_value(serde_json::Value::String(flavor))
        .map_err(|error| js_error(format!("invalid gcode flavor: {error}")))?;
    let values = ares_core::input_shaper_type_names(flavor, include_disable);
    serde_json::to_string(&values).map_err(js_error)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CorneringCalibrationRequest {
    #[serde(rename = "selection_json")]
    selection_json: String,
    #[serde(rename = "options_json")]
    options_json: String,
    start: f64,
    end: f64,
    test_model: i32,
}

/// `Plater::Calib_Cornering` (`Plater.cpp:18105-18168`).
#[wasm_bindgen(js_name = createCorneringCalibrationSession)]
pub fn create_cornering_calibration_session(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    request_json: String,
) -> Result<PlaterSession, JsValue> {
    let CorneringCalibrationRequest {
        selection_json,
        options_json,
        start,
        end,
        test_model,
    } = serde_json::from_str(&request_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let params = CalibParams {
        mode: CalibMode::Cornering,
        start,
        end,
        test_model,
        ..CalibParams::default()
    };
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: &filename,
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    });
    let (session, calibration_edits) = crate::poll_ready(
        ares_core::PlaterSession::calibrate_cornering(input, request, params),
    )
    .map_err(js_error)?
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: Some(calibration_edits),
    })
}

/// `Cornering_Test_Dlg` (`calib_dlg.cpp:1584-1770`): defaults, notes and limits.
#[wasm_bindgen(js_name = corneringDialogInfo)]
pub fn cornering_dialog_info(
    flavor: String,
    max_junction_deviation: f64,
) -> Result<String, JsValue> {
    let flavor: ares_core::GCodeFlavor = serde_json::from_value(serde_json::Value::String(flavor))
        .map_err(|error| js_error(format!("invalid gcode flavor: {error}")))?;
    let info = ares_core::cornering_dialog_info(flavor, max_junction_deviation);
    serde_json::to_string(&info).map_err(js_error)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CorneringValidationRequest {
    flavor: String,
    max_junction_deviation: f64,
    start: Option<f64>,
    end: Option<f64>,
}

#[wasm_bindgen(js_name = validateCornering)]
pub fn validate_cornering(request_json: String) -> Result<String, JsValue> {
    let request: CorneringValidationRequest =
        serde_json::from_str(&request_json).map_err(js_error)?;
    let flavor: ares_core::GCodeFlavor =
        serde_json::from_value(serde_json::Value::String(request.flavor))
            .map_err(|error| js_error(format!("invalid gcode flavor: {error}")))?;
    let validation = ares_core::cornering_validation_message(
        flavor,
        request.max_junction_deviation,
        request.start,
        request.end,
    );
    serde_json::to_string(&validation).map_err(js_error)
}
