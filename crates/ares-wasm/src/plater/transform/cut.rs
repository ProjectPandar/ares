use ares_core::{
    CutConnector, CutConnectorEntry, CutDowel, CutDowelShape, CutFrame, CutGroove,
    CutOrientedConnector, CutPlacement, CutPlaneCutLine, CutPlaneDragMove, CutPlaneDragRotate,
    CutPlug, CutSeparate, CutSnap,
};
use serde::Deserialize;
use serde_json::value::RawValue;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CutOptionsJson {
    connectors: Option<Box<RawValue>>,
    dowel: Option<CutDowel>,
    dowels: Option<Vec<CutDowel>>,
    groove: Option<CutGroove>,
    keep_upper: Option<bool>,
    keep_lower: Option<bool>,
    keep_as_parts: Option<bool>,
    keep_paint: Option<bool>,
    plane: Option<CutFrame>,
    placement: Option<CutPlacement>,
    plug: Option<CutPlug>,
    plugs: Option<Vec<CutPlug>>,
    snap: Option<CutSnap>,
    snaps: Option<Vec<CutSnap>>,
    stored_connectors: Option<bool>,
}

#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
enum OrientedConnectorJson {
    Plug(CutPlug<Vec<f64>>),
    Dowel(OrientedDowelJson),
    Snap(CutSnap<Vec<f64>>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OrientedDowelJson {
    center: Vec<f64>,
    radius: f32,
    depth_per_side: f32,
    radius_tolerance: f32,
    height_tolerance: f32,
    #[serde(default)]
    z_angle: f32,
    shape: Option<DowelShape>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum DowelShape {
    Circle,
    Hexagon,
    Triangle,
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
        z_angle: plug.z_angle,
    })
}

fn dowel_center<const N: usize>(
    dowel: CutDowel<Vec<f64>>,
    diagnostic: &str,
) -> Result<CutDowel<[f64; N]>, JsValue> {
    Ok(CutDowel {
        center: dowel.center.try_into().map_err(|_| js_error(diagnostic))?,
        radius: dowel.radius,
        depth_per_side: dowel.depth_per_side,
        radius_tolerance: dowel.radius_tolerance,
        height_tolerance: dowel.height_tolerance,
        shape: dowel.shape,
        z_angle: dowel.z_angle,
    })
}

fn snap_center<const N: usize>(snap: CutSnap<Vec<f64>>) -> Result<CutSnap<[f64; N]>, JsValue> {
    Ok(CutSnap {
        center: snap
            .center
            .try_into()
            .map_err(|_| js_error(format!("expected a snap center with {N} coordinates")))?,
        radius: snap.radius,
        depth: snap.depth,
        radius_tolerance: snap.radius_tolerance,
        height_tolerance: snap.height_tolerance,
        z_angle: snap.z_angle,
        space_proportion: snap.space_proportion,
        bulge_proportion: snap.bulge_proportion,
    })
}

fn oriented_connector(entry: OrientedConnectorJson) -> Result<CutOrientedConnector, JsValue> {
    match entry {
        OrientedConnectorJson::Plug(plug) => Ok(CutOrientedConnector::Plug(plug_center(plug)?)),
        OrientedConnectorJson::Dowel(entry) => {
            let dowel = CutDowel {
                center: entry
                    .center
                    .try_into()
                    .map_err(|_| js_error("expected a dowel center with 3 coordinates"))?,
                radius: entry.radius,
                depth_per_side: entry.depth_per_side,
                radius_tolerance: entry.radius_tolerance,
                height_tolerance: entry.height_tolerance,
                shape: CutDowelShape::Square,
                z_angle: entry.z_angle,
            };
            Ok(match entry.shape {
                Some(DowelShape::Circle) => CutOrientedConnector::RoundDowel(dowel),
                Some(DowelShape::Hexagon) => CutOrientedConnector::HexagonalDowel(dowel),
                Some(DowelShape::Triangle) => CutOrientedConnector::TriangularDowel(dowel),
                None => CutOrientedConnector::Dowel(dowel),
            })
        }
        OrientedConnectorJson::Snap(snap) => Ok(CutOrientedConnector::Snap(snap_center(snap)?)),
    }
}

impl PlaterSession {
    fn cut_connectors(
        &mut self,
        target: (usize, usize),
        z: f64,
        (plane, connectors): (Option<CutFrame>, &RawValue),
        keep_paint: bool,
    ) -> Result<(), JsValue> {
        if let Some(frame) = plane {
            let connectors = serde_json::from_str::<Vec<OrientedConnectorJson>>(connectors.get())
                .map_err(js_error)?
                .into_iter()
                .map(oriented_connector)
                .collect::<Result<Vec<_>, JsValue>>()?;
            return self
                .session
                .cut_with_oriented_connectors(target, frame, &connectors, keep_paint)
                .map_err(js_error);
        }
        let entries = serde_json::from_str::<Vec<CutConnectorEntry<Vec<f64>>>>(connectors.get())
            .map_err(js_error)?
            .into_iter()
            .map(|entry| {
                Ok(match entry {
                    CutConnectorEntry::Plug(plug) => CutConnectorEntry::Plug(plug_center(plug)?),
                    CutConnectorEntry::Dowel(dowel) => CutConnectorEntry::Dowel(dowel_center(
                        dowel,
                        "expected a dowel center with 2 coordinates",
                    )?),
                    CutConnectorEntry::Snap(snap) => CutConnectorEntry::Snap(snap_center(snap)?),
                })
            })
            .collect::<Result<Vec<_>, JsValue>>()?;
        self.session
            .cut_with_connectors(target, z, &entries, keep_paint)
            .map_err(js_error)
    }
}

fn cut_plane_json(state: &ares_core::CutPlaneState) -> Result<String, JsValue> {
    serde_json::to_string(state).map_err(js_error)
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = cutPlaneOpen)]
    pub fn cut_plane_open(&mut self, object: usize, instance: usize) -> Result<String, JsValue> {
        let state = self
            .session
            .cut_plane_open(object, instance)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneState)]
    pub fn cut_plane_state(&self) -> Option<String> {
        self.session
            .cut_plane_state()
            .and_then(|state| cut_plane_json(&state).ok())
    }

    #[wasm_bindgen(js_name = cutPlaneSetCenter)]
    pub fn cut_plane_set_center(&mut self, x: f64, y: f64, z: f64) -> Result<String, JsValue> {
        let state = self
            .session
            .cut_plane_set_center([x, y, z])
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneSetRotation)]
    pub fn cut_plane_set_rotation(&mut self, x: f64, y: f64, z: f64) -> Result<String, JsValue> {
        let state = self
            .session
            .cut_plane_set_rotation([x, y, z])
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneReset)]
    pub fn cut_plane_reset(&mut self) -> Result<String, JsValue> {
        let state = self.session.cut_plane_reset().map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneClose)]
    pub fn cut_plane_close(&mut self) {
        self.session.cut_plane_close();
    }

    #[wasm_bindgen(js_name = cutPlaneFlip)]
    pub fn cut_plane_flip(&mut self) -> Result<String, JsValue> {
        let state = self.session.cut_plane_flip().map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneShift)]
    pub fn cut_plane_shift(&mut self, delta: f64) -> Result<String, JsValue> {
        let state = self.session.cut_plane_shift(delta).map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneDragMove)]
    pub fn cut_plane_drag_move(&mut self, request: &str) -> Result<String, JsValue> {
        let request: CutPlaneDragMove = serde_json::from_str(request).map_err(js_error)?;
        let state = self
            .session
            .cut_plane_drag_move(request)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneDragRotate)]
    pub fn cut_plane_drag_rotate(&mut self, request: &str) -> Result<String, JsValue> {
        let request: CutPlaneDragRotate = serde_json::from_str(request).map_err(js_error)?;
        let state = self
            .session
            .cut_plane_drag_rotate(request)
            .map_err(js_error)?;
        cut_plane_json(&state)
    }

    #[wasm_bindgen(js_name = cutPlaneCutLine)]
    pub fn cut_plane_cut_line(&mut self, request: &str) -> Result<bool, JsValue> {
        let request: CutPlaneCutLine = serde_json::from_str(request).map_err(js_error)?;
        self.session.cut_plane_cut_line(request).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutPlaneConnectors)]
    pub fn cut_plane_connectors(&self) -> Result<String, JsValue> {
        let connectors = self.session.cut_plane_connectors().map_err(js_error)?;
        serde_json::to_string(&connectors).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorAdd)]
    pub fn cut_connector_add(&mut self, position: &str) -> Result<(), JsValue> {
        let position: [f64; 3] = serde_json::from_str(position).map_err(js_error)?;
        self.session
            .cut_connector_add(position)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorMove)]
    pub fn cut_connector_move(&mut self, index: usize, position: &str) -> Result<(), JsValue> {
        let position: [f64; 3] = serde_json::from_str(position).map_err(js_error)?;
        self.session
            .cut_connector_move(index, position)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorRemove)]
    pub fn cut_connector_remove(&mut self, index: usize) -> Result<(), JsValue> {
        self.session
            .cut_connector_remove(index)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorClear)]
    pub fn cut_connector_clear(&mut self) -> Result<(), JsValue> {
        self.session.cut_connector_clear().map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutPlaneValidation)]
    pub fn cut_plane_validation(&self) -> Result<String, JsValue> {
        let validation = self.session.cut_connector_validation().map_err(js_error)?;
        serde_json::to_string(&validation).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorAddWith)]
    pub fn cut_connector_add_with(
        &mut self,
        position: &str,
        template: &str,
    ) -> Result<String, JsValue> {
        let position: [f64; 3] = serde_json::from_str(position).map_err(js_error)?;
        let template: CutConnector = serde_json::from_str(template).map_err(js_error)?;
        let connector = self
            .session
            .cut_connector_add_with(position, template)
            .map_err(js_error)?;
        serde_json::to_string(&connector).map_err(js_error)
    }

    #[wasm_bindgen(js_name = cutConnectorsReplace)]
    pub fn cut_connectors_replace(&mut self, connectors: &str) -> Result<String, JsValue> {
        let connectors: Vec<CutConnector> = serde_json::from_str(connectors).map_err(js_error)?;
        let connectors = self
            .session
            .cut_connectors_replace(connectors)
            .map_err(js_error)?;
        serde_json::to_string(&connectors).map_err(js_error)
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
        let keep_paint = options.keep_paint.unwrap_or(false);
        if options.stored_connectors == Some(true) {
            if options.groove.is_some()
                || options.connectors.is_some()
                || options.dowel.is_some()
                || options.dowels.is_some()
                || options.plug.is_some()
                || options.plugs.is_some()
                || options.snap.is_some()
                || options.snaps.is_some()
            {
                return Err(js_error(CONNECTOR_OPTIONS_EXCLUSIVE));
            }
            let frame = options
                .plane
                .ok_or_else(|| js_error("a connector cut requires a frame"))?;
            return self
                .session
                .cut_with_stored_connectors(
                    target,
                    frame,
                    options.placement.unwrap_or_default(),
                    keep_paint,
                )
                .map_err(js_error);
        }
        if let Some(groove) = options.groove {
            if !(1..=100).contains(&groove.count) {
                return Err(js_error("Dovetail Count must be in [1, 100]"));
            }
            if options.connectors.is_some()
                || options.dowel.is_some()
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
                return Err(js_error(
                    "groove and other cut options are mutually exclusive",
                ));
            }
            let frame = options
                .plane
                .ok_or_else(|| js_error("a Dovetail cut requires a frame"))?;
            return self
                .session
                .cut_with_groove(target, frame, groove, keep_paint)
                .map_err(js_error);
        }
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
            return self.cut_connectors(target, z, (options.plane, &connectors), keep_paint);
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
                self.session.cut_with_dowel(target, z, dowel, keep_paint)
            }
            (None, Some(dowels), None, None, None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_dowels(target, z, &dowels, keep_paint)
            }
            (None, None, Some(plug), None, None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_plug(target, z, plug, keep_paint)
            }
            (None, None, None, Some(plugs), None, None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_plugs(target, z, &plugs, keep_paint)
            }
            (None, None, None, None, Some(snap), None, None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_snap(target, z, snap, keep_paint)
            }
            (None, None, None, None, None, Some(snaps), None, None, None)
                if options.placement.is_none() && options.plane.is_none() =>
            {
                self.session.cut_with_snaps(target, z, &snaps, keep_paint)
            }
            (None, None, None, None, None, None, Some(true), None, None)
                if options.placement.is_none() =>
            {
                match options.plane {
                    Some(frame) => {
                        self.session.cut_to_parts_with_frame(target, frame, keep_paint)
                    }
                    None => self.session.cut_to_parts(target, z, keep_paint),
                }
            }
            (None, None, None, None, None, None, None, Some(upper), Some(lower)) => {
                let keep = [upper, lower];
                let placement = options.placement.unwrap_or_default();
                match options.plane {
                    Some(frame) => self.session.cut_with_frame(
                        target,
                        frame,
                        CutSeparate {
                            keep,
                            placement,
                            keep_paint,
                        },
                    ),
                    None => self.session.cut_with_placement(
                        target,
                        z,
                        CutSeparate {
                            keep,
                            placement,
                            keep_paint,
                        },
                    ),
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
}
