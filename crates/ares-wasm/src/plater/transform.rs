//! The instance edits of the plater session: moves, rotations, the scale and size fields and the
//! object menu's mirror (`Selection` and `GizmoObjectManipulation` through
//! `ares_core::PlaterSession`).

use ares_core::ScaleEdit;
use ares_core::plater::{AlignParent, AlignType, DistributeType};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

mod cut;
mod parts;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LayOnFacePlaneJson {
    outline: Vec<f64>,
    normal: [f64; 3],
    to_plane_frame: [f64; 16],
    area: f32,
}

/// A scale or size field edit as the web passes it (`ScaleEdit`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScaleEditJson {
    axis: usize,
    value: f64,
    uniform: bool,
}

impl ScaleEditJson {
    fn parse(json: &str) -> Result<ScaleEdit, JsValue> {
        let edit: Self = serde_json::from_str(json).map_err(js_error)?;
        Ok(ScaleEdit {
            axis: edit.axis,
            value: edit.value,
            uniform: edit.uniform,
        })
    }
}

fn vector(values: &[f64]) -> Result<[f64; 3], JsValue> {
    values
        .try_into()
        .map_err(|_| js_error(format!("expected [x, y, z], got {} values", values.len())))
}

#[wasm_bindgen]
impl PlaterSession {
    /// Auto-orients all/selected objects, or objects on the current plate (`OrientJob`).
    #[wasm_bindgen(js_name = autoOrient)]
    pub fn auto_orient(
        &mut self,
        selected_object: Option<u32>,
        current_plate: Option<u32>,
    ) -> Result<(), JsValue> {
        self.session
            .auto_orient(
                selected_object.map(|object| object as usize),
                current_plate.map(|plate| plate as usize),
            )
            .map_err(js_error)
    }

    /// A world move by `displacement` `[x, y, z]` (`Selection::translate`, `GLCanvas3D::do_move`).
    pub fn translate(
        &mut self,
        object: usize,
        instance: usize,
        displacement: Vec<f64>,
    ) -> Result<(), JsValue> {
        self.session
            .translate_instance(object, instance, vector(&displacement)?)
            .map_err(js_error)
    }

    /// A world position field edit (`GizmoObjectManipulation::change_position_value`).
    #[wasm_bindgen(js_name = setPosition)]
    pub fn set_position(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
        value: f64,
    ) -> Result<(), JsValue> {
        self.session
            .set_instance_position(object, instance, axis, value)
            .map_err(js_error)
    }

    /// A world rotation by `radians` `[x, y, z]` (`Selection::rotate`, `GLCanvas3D::do_rotate`).
    pub fn rotate(
        &mut self,
        object: usize,
        instance: usize,
        radians: Vec<f64>,
    ) -> Result<(), JsValue> {
        self.session
            .rotate_instance(object, instance, vector(&radians)?)
            .map_err(js_error)
    }

    /// The instance's bounding sphere `[x, y, z, radius]`: the rotate gizmo's pivot and rings
    /// (`Selection::get_bounding_sphere`).
    #[wasm_bindgen(js_name = boundingSphere)]
    pub fn bounding_sphere(&self, object: usize, instance: usize) -> Result<Vec<f64>, JsValue> {
        self.session
            .bounding_sphere(object, instance)
            .map(|([x, y, z], radius)| vec![x, y, z, radius])
            .map_err(js_error)
    }

    /// The absolute rotation fields in degrees (`GizmoObjectManipulation::update_settings_value`).
    #[wasm_bindgen(js_name = absoluteRotation)]
    pub fn absolute_rotation(&self, object: usize, instance: usize) -> Result<Vec<f64>, JsValue> {
        self.session
            .absolute_rotation(object, instance)
            .map(Vec::from)
            .map_err(js_error)
    }

    /// An absolute rotation field edit (`change_absolute_rotation_value`).
    #[wasm_bindgen(js_name = setAbsoluteRotation)]
    pub fn set_absolute_rotation(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
        degrees: f64,
    ) -> Result<(), JsValue> {
        self.session
            .set_absolute_rotation(object, instance, axis, degrees)
            .map_err(js_error)
    }

    /// The scale (percent) and size (mm) fields, `[scale x, y, z, size x, y, z]`
    /// (`GizmoObjectManipulation::update_settings_value`).
    #[wasm_bindgen(js_name = scaleAndSize)]
    pub fn scale_and_size(&self, object: usize, instance: usize) -> Result<Vec<f64>, JsValue> {
        let (scale, size) = self
            .session
            .scale_and_size(object, instance)
            .map_err(js_error)?;
        Ok([scale, size].concat())
    }

    /// A "Scale ratios" field edit, `edit_json` `{axis, value, uniform}` (`change_scale_value`).
    #[wasm_bindgen(js_name = setScale)]
    pub fn set_scale(
        &mut self,
        object: usize,
        instance: usize,
        edit_json: &str,
    ) -> Result<(), JsValue> {
        let edit = ScaleEditJson::parse(edit_json)?;
        self.session
            .set_scale(object, instance, edit)
            .map_err(js_error)
    }

    /// A scale gizmo drag step by relative world factors `[x, y, z]` (`GLGizmoScale3D`,
    /// `GLCanvas3D::do_scale`).
    pub fn scale(
        &mut self,
        object: usize,
        instance: usize,
        factor: Vec<f64>,
    ) -> Result<(), JsValue> {
        self.session
            .scale_instance(object, instance, vector(&factor)?)
            .map_err(js_error)
    }

    /// A "Size" field edit, `edit_json` `{axis, value, uniform}` (`change_size_value`).
    #[wasm_bindgen(js_name = setSize)]
    pub fn set_size(
        &mut self,
        object: usize,
        instance: usize,
        edit_json: &str,
    ) -> Result<(), JsValue> {
        let edit = ScaleEditJson::parse(edit_json)?;
        self.session
            .set_size(object, instance, edit)
            .map_err(js_error)
    }

    /// The object menu's "Scale to build volume" (`Plater::scale_selection_to_fit_print_volume`).
    #[wasm_bindgen(js_name = scaleToFit)]
    pub fn scale_to_fit(&mut self, object: usize, instance: usize) -> Result<(), JsValue> {
        self.session
            .scale_to_fit(object, instance)
            .map_err(js_error)
    }

    /// The object menu's "Center" (`Plater::center_selection`, `Plater.cpp:10931-10934`).
    #[wasm_bindgen(js_name = centerObject)]
    pub fn center_object(&mut self, object: usize) -> Result<(), JsValue> {
        self.session.center_object(object).map_err(js_error)
    }

    /// The multi-selection menu's "Center" (`MenuFactory::multi_selection_menu`,
    /// `GUI_Factories.cpp:2224`): one shared `Selection::center` displacement
    /// (`Selection.cpp:539-552`) over the selected objects.
    #[wasm_bindgen(js_name = centerObjects)]
    pub fn center_objects(&mut self, objects: Vec<usize>) -> Result<(), JsValue> {
        self.session.center_objects(&objects).map_err(js_error)
    }

    /// The multi-selection menu's "Align/Distribute" submenu align items
    /// (`MenuFactory::append_menu_item_align_distribute`, `GUI_Factories.cpp:2420-2476`):
    /// every selected instance shifts along the type's axis to the selection
    /// extremum of the type's coordinate (0 = `AlignType::Y_MIN` front,
    /// `GUI_Factories.cpp:2453`; 1 = `AlignType::Y_MAX` back, `:2455`;
    /// 2 = `AlignType::X_MIN` left, `:2449`; 3 = `AlignType::X_MAX` right,
    /// `:2451`), through the one `GLGizmoAlignment::align_objects_generic`
    /// path (`GLGizmoAlignment.cpp:277-445`), or to the selection bbox
    /// center of the type's coordinate (4 = `AlignType::CENTER_X`,
    /// `:2450`; 5 = `AlignType::CENTER_Y`, `:2454`), through
    /// `GLGizmoAlignment::align_to_center` (`:136-228`). The Z extremum
    /// types (6 = `AlignType::Z_MIN` bottom, `:2457`; 7 =
    /// `AlignType::Z_MAX` top, `:2459`) ride the same generic path and
    /// the Z center type (8 = `AlignType::CENTER_Z` top-bottom center,
    /// `:2458`) rides the center path; all three carry the core
    /// Auto-Drop gate (`GLGizmoAlignment.cpp:749-750`). The parent code
    /// selects the reference box (`align_parent`): 0 = the selection
    /// (the menu items above), 1 = the holding plate (the Move gizmo
    /// panel's plate mode, `GizmoObjectManipulation.cpp:954-975`,
    /// X/Y types only there).
    #[wasm_bindgen(js_name = align)]
    pub fn align(
        &mut self,
        objects: Vec<usize>,
        align_type: u32,
        align_parent: u32,
    ) -> Result<(), JsValue> {
        let align_type = match align_type {
            0 => AlignType::YMin,
            1 => AlignType::YMax,
            2 => AlignType::XMin,
            3 => AlignType::XMax,
            4 => AlignType::XCenter,
            5 => AlignType::YCenter,
            6 => AlignType::ZMin,
            7 => AlignType::ZMax,
            8 => AlignType::ZCenter,
            other => return Err(js_error(format!("unknown align type {other}"))),
        };
        let align_parent = match align_parent {
            0 => AlignParent::Selection,
            1 => AlignParent::Plate,
            other => return Err(js_error(format!("unknown align parent {other}"))),
        };
        self.session
            .align(&objects, align_type, align_parent)
            .map_err(js_error)
    }

    /// The multi-selection menu's "Align/Distribute" submenu distribute items
    /// (`MenuFactory::append_menu_item_align_distribute`, `GUI_Factories.cpp:2420-2476`):
    /// the interior selected instances shift along the type's axis to equally
    /// spaced bbox centers (0 = `AlignType::DISTRIBUTE_X` left-right,
    /// `GUI_Factories.cpp:2445`; 1 = `AlignType::DISTRIBUTE_Y` front-back,
    /// `:2446`; 2 = `AlignType::DISTRIBUTE_Z` top-bottom, `:2447`),
    /// through `GLGizmoAlignment::distribute_objects`
    /// (`GLGizmoAlignment.cpp:78-94`) into `distribute_objects_generic`
    /// (`:447-531`); the endpoints never move. The Z type carries the
    /// core Auto-Drop gate (`GLGizmoAlignment.cpp:749-750`).
    #[wasm_bindgen(js_name = distribute)]
    pub fn distribute(&mut self, objects: Vec<usize>, distribute_type: u32) -> Result<(), JsValue> {
        let distribute_type = match distribute_type {
            0 => DistributeType::X,
            1 => DistributeType::Y,
            2 => DistributeType::Z,
            other => return Err(js_error(format!("unknown distribute type {other}"))),
        };
        self.session
            .distribute(&objects, distribute_type)
            .map_err(js_error)
    }

    /// The object menu's "Drop" (`Plater::drop_selection`, `Plater.cpp:10936-10939`).
    #[wasm_bindgen(js_name = dropObject)]
    pub fn drop_object(&mut self, object: usize) -> Result<(), JsValue> {
        self.session.drop_object(object).map_err(js_error)
    }

    /// The object menu's "Printable" check item toggle
    /// (`ObjectList::toggle_printable_state`, `GUI_ObjectList.cpp:7172-7227`):
    /// no instance for an object item, one instance for an instance item.
    #[wasm_bindgen(js_name = togglePrintable)]
    pub fn toggle_printable(
        &mut self,
        object: usize,
        instance: Option<usize>,
    ) -> Result<(), JsValue> {
        self.session
            .toggle_printable(object, instance)
            .map_err(js_error)
    }

    /// The multi-selection menu's "Printable" setter
    /// (`Selection::set_printable`, `Selection.cpp:606-635`).
    #[wasm_bindgen(js_name = setPrintable)]
    pub fn set_printable(&mut self, objects: Vec<usize>, value: bool) -> Result<(), JsValue> {
        self.session
            .set_printable(&objects, value)
            .map_err(js_error)
    }

    /// The object menu's "Auto Drop" check item toggle
    /// (`ObjectList::toggle_auto_drop`, `GUI_ObjectList.cpp:7229-7266`):
    /// enabling grounds the objects (`ensure_on_bed`).
    #[wasm_bindgen(js_name = toggleAutoDrop)]
    pub fn toggle_auto_drop(&mut self, objects: Vec<usize>) -> Result<(), JsValue> {
        self.session.toggle_auto_drop(&objects).map_err(js_error)
    }

    /// The multi-selection menu's "Auto Drop" setter
    /// (`Selection::set_auto_drop`, `Selection.cpp:658-685`): no grounding.
    #[wasm_bindgen(js_name = setAutoDrop)]
    pub fn set_auto_drop(&mut self, objects: Vec<usize>, value: bool) -> Result<(), JsValue> {
        self.session
            .set_auto_drop(&objects, value)
            .map_err(js_error)
    }

    /// The object menu's "Clone" item (`Plater::clone_selection`,
    /// `Plater.cpp:22529-22535`): `count` pasted copies of the object
    /// at `object`, then the current plate's arrange when `arrange`
    /// (the settings in use, as the arrange popup passes them).
    #[wasm_bindgen(js_name = cloneObject)]
    pub fn clone_object(
        &mut self,
        object: usize,
        count: u32,
        arrange: bool,
        settings_json: &str,
    ) -> Result<(), JsValue> {
        let settings = if arrange {
            Some(super::SettingsJson::parse(settings_json)?)
        } else {
            None
        };
        self.session
            .clone_object((object, count, settings))
            .map_err(js_error)
    }

    /// The object menu's "Mirror" along `axis` (0 X, 1 Y, 2 Z) (`Plater::mirror`).
    pub fn mirror(&mut self, object: usize, instance: usize, axis: usize) -> Result<(), JsValue> {
        self.session
            .mirror(object, instance, axis)
            .map_err(js_error)
    }

    /// Candidate planes from `libslic3r/LayOnFace.cpp`, for the selected full instance.
    #[wasm_bindgen(js_name = layOnFacePlanes)]
    pub fn lay_on_face_planes(&self, object: usize, instance: usize) -> Result<String, JsValue> {
        let planes = self
            .session
            .lay_on_face_planes(object, instance)
            .map_err(js_error)?;
        let planes = planes
            .into_iter()
            .map(|plane| LayOnFacePlaneJson {
                outline: plane
                    .outline
                    .into_iter()
                    .flat_map(|point| [point.x, point.y, point.z])
                    .collect(),
                normal: plane.normal,
                to_plane_frame: plane.to_plane_frame.to_column_major(),
                area: plane.area,
            })
            .collect::<Vec<_>>();
        serde_json::to_string(&planes).map_err(js_error)
    }

    /// Places the selected grouped face down (`GLGizmoFlatten::on_mouse`, `LayOnFace.cpp`).
    #[wasm_bindgen(js_name = layOnFace)]
    pub fn lay_on_face(
        &mut self,
        object: usize,
        instance: usize,
        normal: Vec<f64>,
    ) -> Result<(), JsValue> {
        self.session
            .lay_on_face(object, instance, vector(&normal)?)
            .map_err(js_error)
    }
}
