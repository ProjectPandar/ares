//! Wasm bindings for Fix Model / Fix All / Fix All Plates (`web-fix-model.md`).

use ares_core::{FixModelReport, ObjectInfoSelection};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[derive(Serialize)]
struct FailureJson {
    model: String,
    reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportJson {
    repaired: Vec<String>,
    failed: Vec<FailureJson>,
    unchanged: usize,
    painting_removed: bool,
    modified_objects: Vec<u32>,
    message: String,
    painting_notice: Option<&'static str>,
}

fn report_json(report: FixModelReport) -> Result<String, JsValue> {
    let message = report.message();
    let painting_notice = report.painting_notice();
    let value = ReportJson {
        repaired: report.repaired,
        failed: report
            .failed
            .into_iter()
            .map(|failure| FailureJson {
                model: failure.model,
                reason: failure.reason,
            })
            .collect(),
        unchanged: report.unchanged,
        painting_removed: report.painting_removed,
        modified_objects: report
            .modified_objects
            .into_iter()
            .map(|index| index as u32)
            .collect(),
        message,
        painting_notice,
    };
    serde_json::to_string(&value).map_err(js_error)
}

/// `ObjectList::fix_through_cgal` object/instance selection: all volumes of the selected objects.
#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = fixModel)]
    pub fn fix_model(&mut self, objects: Vec<u32>, keep_painting: bool) -> Result<String, JsValue> {
        let objects: Vec<usize> = objects.into_iter().map(|object| object as usize).collect();
        let report = self
            .session
            .fix_model_objects(&objects, keep_painting)
            .map_err(js_error)?;
        report_json(report)
    }

    /// Part menu Fix Model: only the selected volume indices of one object.
    #[wasm_bindgen(js_name = fixModelVolumes)]
    pub fn fix_model_volumes(
        &mut self,
        object: u32,
        volumes: Vec<u32>,
        keep_painting: bool,
    ) -> Result<String, JsValue> {
        let volumes: Vec<usize> = volumes.into_iter().map(|volume| volume as usize).collect();
        let report = self
            .session
            .fix_model_volumes(object as usize, &volumes, keep_painting)
            .map_err(js_error)?;
        report_json(report)
    }

    /// Plate menu Fix All (current plate) or Fix All Plates.
    #[wasm_bindgen(js_name = fixAll)]
    pub fn fix_all(&mut self, all_plates: bool, keep_painting: bool) -> Result<String, JsValue> {
        let report = self
            .session
            .fix_all_models(all_plates, keep_painting)
            .map_err(js_error)?;
        report_json(report)
    }

    /// `Plater::show_object_info` text and warning flag for one selected object/instance/volume.
    #[wasm_bindgen(js_name = objectInfo)]
    pub fn object_info(
        &self,
        object: u32,
        instance: u32,
        volume: Option<u32>,
    ) -> Result<String, JsValue> {
        let report = self
            .session
            .object_info(
                object as usize,
                instance as usize,
                volume.map(|index| index as usize),
            )
            .map_err(js_error)?;
        info_json(report)
    }

    /// `Plater::show_object_info` for the browser selection model (empty for no line).
    #[wasm_bindgen(js_name = selectionInfo)]
    pub fn selection_info(
        &self,
        selection_json: &str,
        use_inches: bool,
    ) -> Result<String, JsValue> {
        let input: Vec<SelectionInput> = serde_json::from_str(selection_json).map_err(js_error)?;
        let selection: Vec<ObjectInfoSelection> = input
            .into_iter()
            .map(|item| ObjectInfoSelection {
                object: item.object as usize,
                instance: item.instance.map(|instance| instance as usize),
                volume: item.volume.map(|volume| volume as usize),
            })
            .collect();
        let report = self
            .session
            .selection_info_inches(&selection, use_inches)
            .map_err(js_error)?;
        info_json(report)
    }
}

#[derive(Deserialize)]
struct SelectionInput {
    object: u32,
    instance: Option<u32>,
    volume: Option<u32>,
}

fn info_json(report: ares_core::ObjectInfoReport) -> Result<String, JsValue> {
    let repair = report
        .repair
        .map(|repair| serde_json::json!({"object": repair.object, "volume": repair.volume}));
    serde_json::to_string(&serde_json::json!({
        "text": report.text,
        "warning": report.warning,
        "nonManifoldEdges": report.non_manifold_edges,
        "repair": repair,
    }))
    .map_err(js_error)
}
