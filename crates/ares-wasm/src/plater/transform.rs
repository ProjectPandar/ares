//! The instance edits of the plater session: moves, rotations, the scale and size fields and the
//! object menu's mirror (`Selection` and `GizmoObjectManipulation` through
//! `ares_core::PlaterSession`).

use ares_core::{CutConnectorEntry, CutDowel, CutFrame, CutPlacement, CutPlug, CutSnap, ScaleEdit};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CutOptionsJson {
    connectors: Option<Vec<CutConnectorEntry<Vec<f64>>>>,
    dowel: Option<CutDowel>,
    dowels: Option<Vec<CutDowel>>,
    keep_upper: Option<bool>,
    keep_lower: Option<bool>,
    keep_as_parts: Option<bool>,
    plane: Option<CutFrame>,
    placement: Option<CutPlacement>,
    plug: Option<CutPlug>,
    plugs: Option<Vec<CutPlug>>,
    snap: Option<CutSnap>,
    snaps: Option<Vec<CutSnap>>,
}

const CONNECTOR_OPTIONS_EXCLUSIVE: &str = "connectors and other cut options are mutually exclusive";

fn plug_center<const N: usize>(plug: CutPlug<Vec<f64>>) -> Result<CutPlug<[f64; N]>, JsValue> {
    Ok(CutPlug {
        center: plug
            .center
            .try_into()
            .map_err(|_| js_error(format!("expected a plug center with {N} coordinates")))?,
        style: plug.style,
        shape: plug.shape,
        radius: plug.radius,
        depth: plug.depth,
        radius_tolerance: plug.radius_tolerance,
        height_tolerance: plug.height_tolerance,
    })
}

fn vector(values: &[f64]) -> Result<[f64; 3], JsValue> {
    values
        .try_into()
        .map_err(|_| js_error(format!("expected [x, y, z], got {} values", values.len())))
}

impl PlaterSession {
    fn cut_connectors(
        &mut self,
        target: (usize, usize),
        z: f64,
        plane: Option<CutFrame>,
        connectors: Vec<CutConnectorEntry<Vec<f64>>>,
    ) -> Result<(), JsValue> {
        if let Some(frame) = plane {
            let Ok([CutConnectorEntry::Plug(plug)]) = <[_; 1]>::try_from(connectors) else {
                return Err(js_error(CONNECTOR_OPTIONS_EXCLUSIVE));
            };
            return self
                .session
                .cut_with_oriented_plug(target, frame, plug_center(plug)?)
                .map_err(js_error);
        }
        let entries = connectors
            .into_iter()
            .map(|entry| {
                Ok(match entry {
                    CutConnectorEntry::Plug(plug) => CutConnectorEntry::Plug(plug_center(plug)?),
                    CutConnectorEntry::Dowel(dowel) => CutConnectorEntry::Dowel(dowel),
                    CutConnectorEntry::Snap(snap) => CutConnectorEntry::Snap(snap),
                })
            })
            .collect::<Result<Vec<_>, JsValue>>()?;
        self.session
            .cut_with_connectors(target, z, &entries)
            .map_err(js_error)
    }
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

    pub fn cut(
        &mut self,
        object: usize,
        instance: usize,
        z: f64,
        options: &str,
    ) -> Result<(), JsValue> {
        let options: CutOptionsJson = serde_json::from_str(options).map_err(js_error)?;
        let target = (object, instance);
        if let Some(connectors) = options.connectors {
            if options.dowel.is_some()
                || options.dowels.is_some()
                || options.plug.is_some()
                || options.plugs.is_some()
                || options.snap.is_some()
                || options.snaps.is_some()
                || options.keep_as_parts.is_some()
                || options.keep_upper.is_some()
                || options.keep_lower.is_some()
                || options.placement.is_some()
            {
                return Err(js_error(CONNECTOR_OPTIONS_EXCLUSIVE));
            }
            return self.cut_connectors(target, z, options.plane, connectors);
        }
        if options.snap.is_some() && options.snaps.is_some() {
            return Err(js_error("snap and snaps are mutually exclusive"));
        }
        match (
            options.dowel,
            options.dowels,
            options.plug,
            options.plugs,
            options.snap,
            options.snaps,
            options.keep_as_parts,
            options.keep_upper,
            options.keep_lower,
        ) {
            (Some(dowel), None, None, None, None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_dowel(target, z, dowel)
            }
            (None, Some(dowels), None, None, None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_dowels(target, z, &dowels)
            }
            (None, None, Some(plug), None, None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_plug(target, z, plug)
            }
            (None, None, None, Some(plugs), None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_plugs(target, z, &plugs)
            }
            (None, None, None, None, Some(snap), None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_snap(target, z, snap)
            }
            (None, None, None, None, None, Some(snaps), None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_snaps(target, z, &snaps)
            }
            (None, None, None, None, None, None, Some(true), None, None)
                if options.placement.is_none() =>
            {
                match options.plane {
                    Some(frame) => self.session.cut_to_parts_with_frame(target, frame),
                    None => self.session.cut_to_parts(target, z),
                }
            }
            (None, None, None, None, None, None, None, Some(upper), Some(lower)) => {
                let keep = [upper, lower];
                let placement = options.placement.unwrap_or_default();
                match options.plane {
                    Some(frame) => self.session.cut_with_frame(target, frame, keep, placement),
                    None => self.session.cut_with_placement(target, z, keep, placement),
                }
            }
            _ => {
                return Err(js_error(
                    "expected one of dowel, dowels, plug, plugs, snap, snaps, keepAsParts, or separate keep flags and placement",
                ));
            }
        }
        .map_err(js_error)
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
