//! Brim Ears editing session bindings (`GLGizmoBrimEars.cpp` at v2.5.0).

use ares_core::brim_ears::{BrimEarEntry, BrimEarExPolygon, BrimEarsView};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[derive(Serialize)]
struct EntryJson {
    position: [f32; 3],
    #[serde(rename = "headFrontRadius")]
    head_front_radius: f32,
    selected: bool,
    normal: [f32; 3],
    #[serde(rename = "isError")]
    is_error: bool,
}

#[derive(Serialize)]
struct ExPolygonJson {
    contour: Vec<[i64; 2]>,
    holes: Vec<Vec<[i64; 2]>>,
}

#[derive(Serialize)]
struct ViewJson {
    #[serde(rename = "objectId")]
    object_id: u32,
    #[serde(rename = "objectIndex")]
    object_index: usize,
    instance: usize,
    entries: Vec<EntryJson>,
    #[serde(rename = "firstLayer")]
    first_layer: Vec<ExPolygonJson>,
    #[serde(rename = "detectionRadiusMax")]
    detection_radius_max: f64,
    #[serde(rename = "newPointHeadRadius")]
    new_point_head_radius: f32,
    #[serde(rename = "maxAngle")]
    max_angle: f32,
    #[serde(rename = "detectionRadius")]
    detection_radius: f32,
    #[serde(rename = "selectionEmpty")]
    selection_empty: bool,
    #[serde(rename = "invalidCount")]
    invalid_count: usize,
    #[serde(rename = "brimNotPainted")]
    brim_not_painted: bool,
}

fn entry_json(entry: &BrimEarEntry) -> EntryJson {
    EntryJson {
        position: entry.point.position,
        head_front_radius: entry.point.head_front_radius,
        selected: entry.selected,
        normal: entry.normal,
        is_error: entry.is_error,
    }
}

fn polygon_json(polygon: &BrimEarExPolygon) -> ExPolygonJson {
    ExPolygonJson {
        contour: polygon.contour.clone(),
        holes: polygon.holes.clone(),
    }
}

fn view_json(view: &BrimEarsView) -> Result<String, JsValue> {
    serde_json::to_string(&ViewJson {
        object_id: view.object_id,
        object_index: view.object_index,
        instance: view.instance,
        entries: view.entries.iter().map(entry_json).collect(),
        first_layer: view.first_layer.iter().map(polygon_json).collect(),
        detection_radius_max: view.detection_radius_max,
        new_point_head_radius: view.new_point_head_radius,
        max_angle: view.max_angle,
        detection_radius: view.detection_radius,
        selection_empty: view.selection_empty,
        invalid_count: view.invalid_count,
        brim_not_painted: view.brim_not_painted,
    })
    .map_err(js_error)
}

fn current_view(session: &PlaterSession) -> Result<String, JsValue> {
    let view = session
        .session
        .brim_ears_view()
        .ok_or_else(|| js_error("brim ears is not open"))?;
    view_json(&view)
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = brimEarsOpen)]
    pub fn brim_ears_open(&mut self, object: usize, instance: usize) -> Result<String, JsValue> {
        let view = self
            .session
            .open_brim_ears(object, instance)
            .map_err(js_error)?;
        view_json(&view)
    }

    #[wasm_bindgen(js_name = brimEarsView)]
    pub fn brim_ears_view(&self) -> Result<Option<String>, JsValue> {
        self.session
            .brim_ears_view()
            .as_ref()
            .map(view_json)
            .transpose()
    }

    #[wasm_bindgen(js_name = brimEarsClose)]
    pub fn brim_ears_close(&mut self) -> Result<(), JsValue> {
        self.session.close_brim_ears().map_err(js_error)
    }

    #[wasm_bindgen(js_name = brimEarsAdd)]
    pub fn brim_ears_add(&mut self, x: f32, y: f32, z: f32) -> Result<String, JsValue> {
        self.session.brim_ears_add([x, y, z]).map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSelect)]
    pub fn brim_ears_select(&mut self, index: usize) -> Result<String, JsValue> {
        self.session.brim_ears_select(index).map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsUnselect)]
    pub fn brim_ears_unselect(&mut self, index: usize) -> Result<String, JsValue> {
        self.session.brim_ears_unselect(index).map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsClearSelection)]
    pub fn brim_ears_clear_selection(&mut self) -> Result<String, JsValue> {
        self.session.brim_ears_clear_selection().map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSelectAll)]
    pub fn brim_ears_select_all(&mut self) -> Result<String, JsValue> {
        self.session.brim_ears_select_all().map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsDragStart)]
    pub fn brim_ears_drag_start(&mut self, index: Option<usize>) -> Result<String, JsValue> {
        self.session.brim_ears_drag_start(index).map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsDragTo)]
    pub fn brim_ears_drag_to(&mut self, x: f32, y: f32, z: f32) -> Result<String, JsValue> {
        self.session
            .brim_ears_drag_to([x, y, z])
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsDragMoved)]
    pub fn brim_ears_drag_moved(&self) -> bool {
        self.session.brim_ears_drag_moved()
    }

    #[wasm_bindgen(js_name = brimEarsDragPrepareSnapshot)]
    pub fn brim_ears_drag_prepare_snapshot(&mut self) -> Result<String, JsValue> {
        self.session
            .brim_ears_drag_prepare_snapshot()
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsDragEnd)]
    pub fn brim_ears_drag_end(&mut self) -> Result<String, JsValue> {
        self.session.brim_ears_drag_end().map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsDeleteSelected)]
    pub fn brim_ears_delete_selected(&mut self) -> Result<String, JsValue> {
        self.session.brim_ears_delete_selected().map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsDeleteAll)]
    pub fn brim_ears_delete_all(&mut self) -> Result<String, JsValue> {
        self.session.brim_ears_delete_all().map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSetNewRadius)]
    pub fn brim_ears_set_new_radius(&mut self, value: f32) -> Result<String, JsValue> {
        self.session
            .brim_ears_set_new_radius(value)
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSetSelectedRadius)]
    pub fn brim_ears_set_selected_radius(&mut self, value: f32) -> Result<String, JsValue> {
        self.session
            .brim_ears_set_selected_radius(value)
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsWheelRadius)]
    pub fn brim_ears_wheel_radius(&mut self, up: bool) -> Result<String, JsValue> {
        self.session.brim_ears_wheel_radius(up).map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSetMaxAngle)]
    pub fn brim_ears_set_max_angle(&mut self, value: f32) -> Result<String, JsValue> {
        self.session
            .brim_ears_set_max_angle(value)
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSetDetectionRadius)]
    pub fn brim_ears_set_detection_radius(&mut self, value: f32) -> Result<String, JsValue> {
        self.session
            .brim_ears_set_detection_radius(value)
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsAutoGenerateArea)]
    pub fn brim_ears_auto_generate_area(&mut self, area: usize) -> Result<String, JsValue> {
        self.session
            .brim_ears_auto_generate_area(area)
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsAutoGenerateFinish)]
    pub fn brim_ears_auto_generate_finish(&mut self) -> Result<String, JsValue> {
        self.session
            .brim_ears_auto_generate_finish()
            .map_err(js_error)?;
        current_view(self)
    }

    #[wasm_bindgen(js_name = brimEarsSetBrimTypePainted)]
    pub fn brim_ears_set_brim_type_painted(&mut self) -> Result<String, JsValue> {
        self.session
            .brim_ears_set_brim_type_painted()
            .map_err(js_error)?;
        current_view(self)
    }
}
