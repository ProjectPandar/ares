//! Clipboard copy, cut, paste and group clone of the plater session
//! (`docs/architecture/web-plate-copy-paste.md`).

use ares_core::plater::Clipboard;
use ares_core::{SettingsClipboard, SliceError};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, SettingsJson, js_error};

/// The selection clipboard (`Selection::m_clipboard`, `GUI/Selection.hpp:113-140`) and the object
/// list's (`ObjectList::m_clipboard`, `GUI_ObjectList.hpp:120-138`).
#[wasm_bindgen]
#[derive(Default)]
pub struct PlaterClipboard {
    clipboard: Clipboard,
    pub(super) settings: SettingsClipboard,
}

#[wasm_bindgen]
impl PlaterClipboard {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }
}

impl PlaterClipboard {
    /// The clipboard for a copy of objects or parts, which forgets copied settings and ranges
    /// (`ObjectList::copy_to_clipboard`, `GUI_ObjectList.cpp:1783-1801`).
    fn selection(&mut self) -> &mut Clipboard {
        self.settings = SettingsClipboard::default();
        &mut self.clipboard
    }
}

fn selection_triples(selection: Vec<usize>) -> Result<Vec<(usize, usize, usize)>, JsValue> {
    if !selection.len().is_multiple_of(3) {
        return Err(js_error(SliceError::InvalidInput(
            "selection must be (object, instance, volume) triples".to_owned(),
        )));
    }
    Ok(selection
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[object, instance, volume]| (object, instance, volume))
        .collect())
}

/// A refused part of a cut object goes to the worker as its `[object, volume]`, for the question
/// that Native asks there.
fn part_error(error: SliceError) -> JsValue {
    match error {
        SliceError::CutCorrespondence { object, part } => {
            js_sys::Array::of2(&object.into(), &part.into()).into()
        }
        error => js_error(error),
    }
}

pub(super) fn selection_pairs(selection: Vec<usize>) -> Result<Vec<(usize, usize)>, JsValue> {
    if !selection.len().is_multiple_of(2) {
        return Err(js_error(SliceError::InvalidInput(
            "selection must be (object, instance) pairs".to_owned(),
        )));
    }
    Ok(selection
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[object, instance]| (object, instance))
        .collect())
}

#[wasm_bindgen]
impl PlaterSession {
    /// Copy of the selected whole instances (`Plater::copy_selection_to_clipboard`).
    #[wasm_bindgen(js_name = copySelection)]
    pub fn copy_selection(
        &self,
        selection: Vec<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        self.session
            .copy_objects(&selection, clipboard.selection())
            .map_err(js_error)
    }

    /// Cut of the selected whole instances (`Plater::cut_selection_to_clipboard`).
    #[wasm_bindgen(js_name = cutSelection)]
    pub fn cut_selection(
        &mut self,
        selection: Vec<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        self.session
            .cut_objects(&selection, clipboard.selection())
            .map_err(js_error)
    }

    /// The Edit menu's "Delete Selected" (`Plater::remove_selected` -> `Selection::erase`).
    #[wasm_bindgen(js_name = deleteSelection)]
    pub fn delete_selection(&mut self, selection: Vec<usize>) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        self.session.delete_selection(&selection).map_err(js_error)
    }

    /// Paste from the clipboard (`Plater::paste_from_clipboard`).
    #[wasm_bindgen(js_name = pasteClipboard)]
    pub fn paste_clipboard(&mut self, clipboard: &PlaterClipboard) -> Result<(), JsValue> {
        self.session
            .paste_objects(&clipboard.clipboard)
            .map_err(js_error)
    }

    /// Copy of the selected parts (`Plater::copy_selection_to_clipboard`).
    #[wasm_bindgen(js_name = copyParts)]
    pub fn copy_parts(
        &self,
        selection: Vec<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_triples(selection)?;
        self.session
            .copy_parts(&selection, clipboard.selection())
            .map_err(js_error)
    }

    /// Cut of the selected parts (`Plater::cut_selection_to_clipboard`).
    #[wasm_bindgen(js_name = cutParts)]
    pub fn cut_parts(
        &mut self,
        selection: Vec<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_triples(selection)?;
        self.session
            .cut_parts(&selection, clipboard.selection())
            .map_err(part_error)
    }

    /// "Delete Selected" of parts (`Plater::remove_selected` -> `Selection::erase`).
    #[wasm_bindgen(js_name = deleteVolumes)]
    pub fn delete_volumes(&mut self, selection: Vec<usize>) -> Result<(), JsValue> {
        let selection = selection_triples(selection)?;
        self.session.delete_volumes(&selection).map_err(part_error)
    }

    /// The object list's Delete key on part rows (`ObjectList::remove`).
    #[wasm_bindgen(js_name = removeParts)]
    pub fn remove_parts(&mut self, selection: Vec<usize>) -> Result<(), JsValue> {
        let selection = selection_triples(selection)?;
        self.session.remove_parts(&selection).map_err(part_error)
    }

    /// The instances "Delete All" of the plate menu selects, as JSON pairs
    /// (`Selection::get_volume_idxs_from_plate`).
    #[wasm_bindgen(js_name = plateInstances)]
    pub fn plate_instances(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.session.plate_instances()).map_err(js_error)
    }

    /// "Invalidate cut info" (`ObjectList::invalidate_cut_info_for_object`).
    #[wasm_bindgen(js_name = invalidateCutInfo)]
    pub fn invalidate_cut_info(&mut self, object: usize) -> Result<(), JsValue> {
        self.session.invalidate_cut_info(object).map_err(js_error)
    }

    /// "Delete all connectors" (`ObjectList::delete_all_connectors_for_object`).
    #[wasm_bindgen(js_name = deleteAllConnectors)]
    pub fn delete_all_connectors(&mut self, object: usize) -> Result<(), JsValue> {
        self.session.delete_all_connectors(object).map_err(js_error)
    }

    /// Paste of copied parts into an instance (`Selection::paste_volumes_from_clipboard`).
    #[wasm_bindgen(js_name = pasteParts)]
    pub fn paste_parts(
        &mut self,
        object: usize,
        instance: usize,
        clipboard: &PlaterClipboard,
    ) -> Result<(), JsValue> {
        self.session
            .paste_parts(object, instance, &clipboard.clipboard)
            .map_err(js_error)
    }

    /// Clone the selection `count` times (`CloneDialog.cpp:85-125`), then optionally arrange
    /// the current plate with the settings in `settings_json`; `None` skips arranging.
    #[wasm_bindgen(js_name = cloneObjects)]
    pub fn clone_objects(
        &mut self,
        selection: Vec<usize>,
        count: u32,
        settings_json: Option<String>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        let settings = settings_json
            .as_deref()
            .map(SettingsJson::parse)
            .transpose()?;
        self.session
            .clone_objects(&selection, count, settings, &mut clipboard.clipboard)
            .map_err(js_error)
    }
}
