use super::super::value::{Config, Value};
use super::{Data, route};
use crate::{
    ProjectSettings, SliceError,
    geometry::{BoundingBox, CoordinateScale},
};

pub(super) struct WaitPosition {
    startup: [f32; 2],
    tower_center_x: f64,
    shared_x: [f64; 2],
}

impl WaitPosition {
    pub(super) fn new(
        data: &Data,
        tower_position: [f32; 2],
        settings: &ProjectSettings,
        scale: CoordinateScale,
    ) -> Result<Self, SliceError> {
        let angle = std::f32::consts::PI
            * settings.process.print.wipe_tower_rotation_angle.0 as f32
            / 180.0;
        let [x, y] = data.fake_position(tower_position, (!data.type1).then_some(angle));
        let [[min_x, min_y], [max_x, max_y]] = data.bounding_box_mm(scale);
        // GCode.cpp:3804–3818 translates the local box without rotating its corners.
        let [min_x, max_x] = [min_x + f64::from(x), max_x + f64::from(x)];
        let center_x = (min_x + max_x) / 2.0;
        let center_y = ((min_y + f64::from(y) + (max_y + f64::from(y))) / 2.0) as f32;
        let (bed_min, bed_max) = settings
            .printer
            .remaining
            .printable_area
            .0
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), point| {
                (lo.min(point.x), hi.max(point.x))
            });
        let x = if center_x < (bed_min + bed_max) / 2.0 {
            (max_x + 2.0) as f32
        } else {
            (min_x - 2.0) as f32
        };
        let polygons = route::shared_printable_polygons(settings, scale).map_err(|_| {
            SliceError::InvalidInput("the shared printable area intersection failed".to_owned())
        })?;
        let shared_x = BoundingBox::from_polygons(&polygons).map_or([0.0; 2], |bounds| {
            [
                scale.unscale(bounds.min().x()),
                scale.unscale(bounds.max().x()),
            ]
        });
        Ok(Self {
            startup: [clamp_x(x, shared_x), center_y],
            tower_center_x: center_x,
            shared_x,
        })
    }

    pub(super) fn insert_startup(&self, config: &mut Config) {
        insert(config, Some(self.startup));
    }

    pub(super) fn insert_change(&self, config: &mut Config, [x, y]: [f32; 2]) {
        // GCode.cpp:1350–1367: Type1's translated box uses the same position plus rib offset.
        let x = if f64::from(x) < self.tower_center_x {
            x - 2.0
        } else {
            x + 2.0
        };
        insert(config, Some([clamp_x(x, self.shared_x), y]));
    }
}

fn clamp_x(x: f32, [min, max]: [f64; 2]) -> f32 {
    f64::from(x).clamp(min, max) as f32
}

pub(in crate::project_slice::gcode_emit) fn insert(
    config: &mut Config,
    position: Option<[f32; 2]>,
) {
    let [x, y] = position.unwrap_or_default().map(f64::from);
    let valid = position.is_some();
    for [x_key, y_key, valid_key] in [
        [
            "wipe_tower_wait_pos_x",
            "wipe_tower_wait_pos_y",
            "wipe_tower_wait_pos_valid",
        ],
        [
            "wipe_tower_center_pos_x",
            "wipe_tower_center_pos_y",
            "wipe_tower_center_pos_valid",
        ],
    ] {
        config.insert(x_key, Value::number(x));
        config.insert(y_key, Value::number(y));
        config.insert(valid_key, Value::option_bool(valid));
    }
}
