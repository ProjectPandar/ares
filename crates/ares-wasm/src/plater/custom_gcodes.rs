use ares_core::{
    CustomGCodeInfo, CustomGCodeMode, GuiProfileSliceRequest, LayerSliderMode, ProfileSliceRequest,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

/// One `CustomGCode::Item` of a plate's set (`CustomGCode.hpp:24-43`).
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TickView {
    print_z: f64,
    #[serde(rename = "type")]
    kind: TickType,
    extruder: i32,
    color: String,
    extra: String,
}

/// `CustomGCode::Type` (`CustomGCode.hpp:14-22`).
#[derive(Deserialize, Serialize)]
enum TickType {
    ColorChange,
    PausePrint,
    ToolChange,
    Template,
    Custom,
    Unknown,
}

/// `CustomGCode::Mode` (`CustomGCode.hpp:68-76`).
#[derive(Deserialize, Serialize)]
enum TickMode {
    Undef,
    SingleExtruder,
    MultiAsSingle,
    MultiExtruder,
}

/// A plate's `CustomGCode::Info` (`CustomGCode.hpp:82-92`).
#[derive(Deserialize, Serialize)]
struct TicksView {
    mode: TickMode,
    ticks: Vec<TickView>,
}

/// A plate's set with the slider state the Preview computes for it
/// (`update_layers_slider_mode`, `GUI_Preview.cpp:498-543`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SliderTicksView {
    #[serde(flatten)]
    ticks: TicksView,
    can_change_colour: bool,
    only_extruder: i32,
    sequential: bool,
    spiral_vase: bool,
    template_custom_gcode: String,
    machine_pause_gcode: String,
}

fn mode_view(mode: CustomGCodeMode) -> TickMode {
    match mode {
        CustomGCodeMode::Undef => TickMode::Undef,
        CustomGCodeMode::SingleExtruder => TickMode::SingleExtruder,
        CustomGCodeMode::MultiAsSingle => TickMode::MultiAsSingle,
        CustomGCodeMode::MultiExtruder => TickMode::MultiExtruder,
    }
}

fn tick_views(info: &CustomGCodeInfo) -> Vec<TickView> {
    info.gcodes
        .iter()
        .map(|item| TickView {
            print_z: item.print_z,
            kind: match item.kind {
                CustomGCodeType::ColorChange => TickType::ColorChange,
                CustomGCodeType::PausePrint => TickType::PausePrint,
                CustomGCodeType::ToolChange => TickType::ToolChange,
                CustomGCodeType::Template => TickType::Template,
                CustomGCodeType::Custom => TickType::Custom,
                CustomGCodeType::Unknown => TickType::Unknown,
            },
            extruder: item.extruder,
            color: item.color.clone(),
            extra: item.extra.clone(),
        })
        .collect()
}

impl From<TicksView> for CustomGCodeInfo {
    fn from(view: TicksView) -> Self {
        Self {
            mode: match view.mode {
                TickMode::Undef => CustomGCodeMode::Undef,
                TickMode::SingleExtruder => CustomGCodeMode::SingleExtruder,
                TickMode::MultiAsSingle => CustomGCodeMode::MultiAsSingle,
                TickMode::MultiExtruder => CustomGCodeMode::MultiExtruder,
            },
            gcodes: view
                .ticks
                .into_iter()
                .map(|tick| {
                    let kind = match tick.kind {
                        TickType::ColorChange => CustomGCodeType::ColorChange,
                        TickType::PausePrint => CustomGCodeType::PausePrint,
                        TickType::ToolChange => CustomGCodeType::ToolChange,
                        TickType::Template => CustomGCodeType::Template,
                        TickType::Custom => CustomGCodeType::Custom,
                        TickType::Unknown => CustomGCodeType::Unknown,
                    };
                    CustomGCodeItem {
                        print_z: tick.print_z,
                        kind,
                        raw_kind: kind.number(),
                        extruder: tick.extruder,
                        color: tick.color,
                        extra: tick.extra,
                    }
                })
                .collect(),
        }
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The 0-based plate's custom G-codes, which the layer slider shows as its
    /// ticks (`IMSlider::SetTicksValues`), with the slider's mode for the
    /// plate, as JSON `{mode, ticks, canChangeColour}`.
    #[wasm_bindgen(js_name = plateTicks)]
    pub fn plate_ticks(&self, plate: usize) -> Result<String, JsValue> {
        let slider = self.session.plate_slider_mode(plate).map_err(js_error)?;
        let gcode = &self.session.project().settings().printer.gcode;
        self.plate_ticks_json(
            plate,
            slider,
            gcode.template_custom_gcode.0.clone(),
            gcode.machine_pause_gcode.0.clone(),
        )
    }

    /// The plate's ticks with the pause and template scripts of the selected presets.
    #[wasm_bindgen(js_name = plateTicksWithProfiles)]
    pub fn plate_ticks_with_profiles(
        &self,
        plate: usize,
        catalog: &PresetCatalog,
        request_json: &str,
    ) -> Result<String, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        let (slider, template_custom_gcode, machine_pause_gcode) = self
            .session
            .plate_slider_gcodes_with_profiles(
                plate,
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: &self.filename,
                    catalog_json: catalog.catalog_json(),
                    selection_json: &selection,
                    plate: None,
                    overrides: &overrides,
                    placement: ares_core::Placement::None,
                }),
            )
            .map_err(js_error)?;
        self.plate_ticks_json(plate, slider, template_custom_gcode, machine_pause_gcode)
    }

    /// The plate's ticks with the project's settings and option overrides.
    #[wasm_bindgen(js_name = plateTicksWithOverrides)]
    pub fn plate_ticks_with_overrides(
        &self,
        plate: usize,
        overrides_json: &str,
    ) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        let (slider, template_custom_gcode, machine_pause_gcode) = self
            .session
            .plate_slider_gcodes_with_overrides(plate, &overrides)
            .map_err(js_error)?;
        self.plate_ticks_json(plate, slider, template_custom_gcode, machine_pause_gcode)
    }

    /// Replaces the 0-based plate's custom G-codes with the slider's set, as
    /// its commit does (`Plater.cpp:8200`).
    #[wasm_bindgen(js_name = setPlateTicks)]
    pub fn set_plate_ticks(&mut self, plate: usize, ticks_json: &str) -> Result<(), JsValue> {
        let view: TicksView = serde_json::from_str(ticks_json).map_err(js_error)?;
        self.session
            .set_plate_custom_gcodes(plate, view.into())
            .map_err(js_error)
    }
}

impl PlaterSession {
    fn plate_ticks_json(
        &self,
        plate: usize,
        slider: LayerSliderMode,
        template_custom_gcode: String,
        machine_pause_gcode: String,
    ) -> Result<String, JsValue> {
        let info = self.session.plate_custom_gcodes(plate).map_err(js_error)?;
        let view = SliderTicksView {
            // A commit carries the slider's own mode, not the loaded set's
            // (`m_force_mode_apply`, `IMSlider.cpp:267`, `:201`).
            ticks: TicksView {
                mode: mode_view(slider.mode),
                ticks: tick_views(&info),
            },
            can_change_colour: slider.can_change_colour,
            only_extruder: slider.only_extruder,
            sequential: slider.sequential,
            spiral_vase: slider.spiral_vase,
            template_custom_gcode,
            machine_pause_gcode,
        };
        serde_json::to_string(&view).map_err(js_error)
    }
}
