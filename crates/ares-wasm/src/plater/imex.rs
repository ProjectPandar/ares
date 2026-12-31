use ares_core::{GuiProfileSliceRequest, PlateImexModes, ProfileSliceRequest};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

#[derive(Serialize)]
struct ImexRectView {
    min: [f64; 2],
    max: [f64; 2],
}

#[derive(Serialize)]
struct ImexZonesView {
    copy: Vec<ImexRectView>,
    mirror: Vec<ImexRectView>,
    collision: Vec<ImexRectView>,
    margin: Vec<ImexRectView>,
}

fn rect_views(rects: &[ares_core::arrangement::imex::BoundingBoxf]) -> Vec<ImexRectView> {
    rects
        .iter()
        .map(|rect| ImexRectView {
            min: rect.min,
            max: rect.max,
        })
        .collect()
}

#[derive(Serialize)]
struct ImexGhostView {
    head: i32,
    filament: Option<i32>,
    transform: [f64; 16],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImexMarkerCarriageView {
    phys_head: i32,
    filament: Option<i32>,
    mirror_x: bool,
    mirror_y: bool,
    x_term: f64,
    y_term: f64,
    box_offset_x: f64,
    box_offset_y: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImexMarkerPlanView {
    carriages: Vec<ImexMarkerCarriageView>,
    pri_head: i32,
    pri_filament: Option<i32>,
    pri_box_offset_x: f64,
    pri_box_offset_y: f64,
    box_wx: f64,
    box_wy: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImexPlateView {
    stored: String,
    effective: String,
    kind: &'static str,
    conflict: bool,
    head_filament_map: std::collections::BTreeMap<i32, i32>,
    zones: ImexZonesView,
    ghosts: Vec<ImexGhostView>,
    markers: ImexMarkerPlanView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImexModesView {
    is_imex: bool,
    choices: Vec<String>,
    head_filaments: std::collections::BTreeMap<i32, Vec<i32>>,
    viz_theme: ares_core::ImexVizTheme,
    plates: Vec<ImexPlateView>,
}

fn view(modes: PlateImexModes) -> String {
    let view = ImexModesView {
        is_imex: modes.is_imex,
        choices: modes.choices,
        head_filaments: modes.head_filaments,
        viz_theme: modes.viz_theme,
        plates: modes
            .plates
            .into_iter()
            .map(|plate| ImexPlateView {
                stored: plate.stored,
                effective: plate.effective,
                kind: plate.kind,
                conflict: plate.conflict,
                head_filament_map: plate.head_filament_map,
                zones: ImexZonesView {
                    copy: rect_views(&plate.zones.copy),
                    mirror: rect_views(&plate.zones.mirror),
                    collision: rect_views(&plate.zones.collision),
                    margin: rect_views(&plate.zones.margin),
                },
                ghosts: plate
                    .ghosts
                    .into_iter()
                    .map(|ghost| ImexGhostView {
                        head: ghost.head,
                        filament: ghost.filament,
                        transform: ghost.transform.to_column_major(),
                    })
                    .collect(),
                markers: ImexMarkerPlanView {
                    carriages: plate
                        .markers
                        .carriages
                        .into_iter()
                        .map(|carriage| ImexMarkerCarriageView {
                            phys_head: carriage.phys_head,
                            filament: carriage.filament,
                            mirror_x: carriage.mirror_x,
                            mirror_y: carriage.mirror_y,
                            x_term: carriage.x_term,
                            y_term: carriage.y_term,
                            box_offset_x: carriage.box_offset_x,
                            box_offset_y: carriage.box_offset_y,
                        })
                        .collect(),
                    pri_head: plate.markers.pri_head,
                    pri_filament: plate.markers.pri_filament,
                    pri_box_offset_x: plate.markers.pri_box_offset_x,
                    pri_box_offset_y: plate.markers.pri_box_offset_y,
                    box_wx: plate.markers.box_wx,
                    box_wy: plate.markers.box_wy,
                },
            })
            .collect(),
    };
    serde_json::to_string(&view).expect("IMEX modes serialize")
}

#[wasm_bindgen]
impl PlaterSession {
    /// The opened project's IDEX/IQEX state (`is_imex`, choices and per-plate stored, effective,
    /// kind, conflict).
    #[wasm_bindgen(js_name = plateImexModes)]
    pub fn plate_imex_modes(&self) -> Result<String, JsValue> {
        self.session.plate_imex_modes().map(view).map_err(js_error)
    }

    /// The IDEX/IQEX state composed with the project's option overrides.
    #[wasm_bindgen(js_name = plateImexModesWithOverrides)]
    pub fn plate_imex_modes_with_overrides(&self, overrides_json: &str) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        self.session
            .plate_imex_modes_with_overrides(&overrides)
            .map(view)
            .map_err(js_error)
    }

    /// The IDEX/IQEX state composed from the selected presets and their edits.
    #[wasm_bindgen(js_name = plateImexModesWithProfiles)]
    pub fn plate_imex_modes_with_profiles(
        &self,
        catalog: &PresetCatalog,
        request_json: &str,
    ) -> Result<String, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        self.session
            .plate_imex_modes_with_profiles(GuiProfileSliceRequest(ProfileSliceRequest {
                filename: &self.filename,
                catalog_json: catalog.catalog_json(),
                selection_json: &selection,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            }))
            .map(view)
            .map_err(js_error)
    }
}
