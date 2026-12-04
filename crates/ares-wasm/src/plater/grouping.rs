//! A plate's filament grouping dialog (`Plater::open_filament_map_setting_dialog`,
//! `Plater.cpp:23269-23330`), on `ares_core::PlaterSession`.

use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

/// The dialog's inputs, as JSON.
#[derive(Serialize)]
struct Grouping<'a> {
    mode: &'a str,
    maps: Option<&'a [i32]>,
    used: &'a [i32],
}

#[wasm_bindgen]
impl PlaterSession {
    /// The plate's own `filament_map_mode` and `filament_map` and the 1-based filaments it uses,
    /// as JSON, for the 0-based `index`.
    #[wasm_bindgen(js_name = plateFilamentGrouping)]
    pub fn plate_filament_grouping(&self, index: usize) -> Result<String, JsValue> {
        let read = self
            .session
            .plate_filament_grouping(index)
            .map_err(js_error)?;
        let grouping = Grouping {
            mode: &read.grouping.mode,
            maps: read.grouping.maps.as_deref(),
            used: &read.used,
        };
        Ok(serde_json::to_string(&grouping).expect("a plate grouping serializes"))
    }

    /// The dialog's OK on the 0-based `index`: `mode`, with `maps` for Manual. Returns whether
    /// the grouping changed.
    #[wasm_bindgen(js_name = setPlateFilamentGrouping)]
    pub fn set_plate_filament_grouping(
        &mut self,
        index: usize,
        mode: &str,
        maps: Option<Vec<i32>>,
    ) -> Result<bool, JsValue> {
        self.session
            .set_plate_filament_grouping(index, mode, maps)
            .map_err(js_error)
    }
}
