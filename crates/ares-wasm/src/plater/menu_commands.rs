//! Object/part/plate rename, object order and cut-info invalidation
//! (`GUI_ObjectList.cpp:1200-1290, 3719-3748, 7097-7160`; `Plater.cpp:24054-24073`).

use ares_core::ObjectOrder;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// `ObjectList::update_name_in_model` for an object.
    #[wasm_bindgen(js_name = renameObject)]
    pub fn rename_object(&mut self, object: usize, name: String) -> Result<bool, JsValue> {
        self.session.rename_object(object, &name).map_err(js_error)
    }

    /// `ObjectList::update_name_in_model` for a part.
    #[wasm_bindgen(js_name = renamePart)]
    pub fn rename_part(
        &mut self,
        object: usize,
        volume: usize,
        name: String,
    ) -> Result<bool, JsValue> {
        self.session
            .rename_part(object, volume, &name)
            .map_err(js_error)
    }

    /// `Plater::rename_plate` (`Plater.cpp:24054-24073`).
    #[wasm_bindgen(js_name = renamePlate)]
    pub fn rename_plate(&mut self, plate: usize, name: String) -> bool {
        self.session.rename_plate(plate, &name)
    }

    /// Whether the edited config has a template that mentions `plate_name`
    /// (`PartPlate.cpp:4372-4382`), so renaming invalidates its G-code.
    #[wasm_bindgen(js_name = usesPlateName)]
    pub fn uses_plate_name(&self) -> bool {
        self.session.uses_plate_name()
    }

    /// `ObjectList::delete_all_connectors_for_object` (`GUI_ObjectList.cpp:3759-3794`).
    #[wasm_bindgen(js_name = deleteAllConnectors)]
    pub fn delete_all_connectors(&mut self, object: usize) -> Result<(), JsValue> {
        self.session
            .delete_all_connectors(object)
            .map(|_| ())
            .map_err(js_error)
    }

    /// `ObjectList::split_instances` (`GUI_ObjectList.cpp:6395-6416`).
    #[wasm_bindgen(js_name = splitInstances)]
    pub fn split_instances(&mut self, object: usize, instances: Vec<u32>) -> Result<bool, JsValue> {
        let instances = instances
            .into_iter()
            .map(|i| i as usize)
            .collect::<Vec<_>>();
        self.session
            .split_instances(object, &instances)
            .map_err(js_error)
    }

    /// `ObjectList::order_objects` (`GUI_ObjectList.cpp:7121-7160`): `order` is
    /// `name`, `filament`, `height` or `size`.
    #[wasm_bindgen(js_name = orderObjects)]
    pub fn order_objects(&mut self, order: &str, all_plates: bool) -> Result<bool, JsValue> {
        let order = ObjectOrder::from_name(order)
            .ok_or_else(|| JsValue::from_str(&format!("unknown object order: {order}")))?;
        self.session
            .order_objects(order, all_plates)
            .map_err(js_error)
    }

    /// `Plater::priv::can_set_instance_to_object` (`Plater.cpp:14898-14902`).
    #[wasm_bindgen(js_name = canSetInstanceToObject)]
    pub fn can_set_instance_to_object(&self, object: usize) -> bool {
        self.session.can_set_instance_to_object(object)
    }

    /// The rows that take a dragged row (`ObjectList::can_drop`, `GUI_ObjectList.cpp:2006-2078`):
    /// objects, or with `volume` the visible parts of `object`.
    #[wasm_bindgen(js_name = listDropTargets)]
    pub fn list_drop_targets(&self, object: usize, volume: Option<usize>) -> Vec<u32> {
        self.session.list_drop_targets(object, volume)
    }

    #[wasm_bindgen(js_name = moveObject)]
    pub fn move_object(&mut self, from: usize, to: usize) -> Result<bool, JsValue> {
        self.session
            .move_object(from, to)
            .map(|moved| moved.is_some())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = moveVolume)]
    pub fn move_volume(&mut self, object: usize, from: usize, to: usize) -> Result<bool, JsValue> {
        self.session
            .move_volume(object, from, to)
            .map(|moved| moved.is_some())
            .map_err(js_error)
    }

    /// `ObjectList::invalidate_cut_info_for_object` (`GUI_ObjectList.cpp:3729-3748`).
    #[wasm_bindgen(js_name = invalidateCut)]
    pub fn invalidate_cut(&mut self, object: usize) -> Result<bool, JsValue> {
        self.session.invalidate_cut(object).map_err(js_error)
    }
}
