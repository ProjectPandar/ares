//! Session plate and notice value types.

/// One plate of the session: its grid origin and instances.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaterPlate {
    pub origin: [f64; 2],
    /// `PartPlate::get_plate_name`: the saved `plater_name`, empty when unset.
    pub name: String,
    /// `(object index, instance index)` pairs.
    pub instances: Vec<(usize, usize)>,
    /// The loaded plate (0-based) this plate is, `None` for an added plate.
    pub source: Option<usize>,
    /// The plate's own `bed_type` metadata, else None (project bed type).
    pub bed_type: Option<String>,
    /// The grouping its dialog set, over the source plate's keys.
    pub grouping: Option<crate::PlateGrouping>,
    /// The filament sequences its dialog set, over the source plate's keys.
    pub sequences: Option<crate::PlateSequences>,
    /// The plate's own `spiral_mode` key: `Some` owns the key, `None` inherits.
    pub spiral_mode: Option<bool>,
    /// `PartPlate::is_locked` (`bbs_3mf.cpp:8445`).
    pub locked: bool,
    /// `PartPlateList`: plate width, depth and height in millimetres (`m_plate_width`,
    /// `m_plate_depth`, `m_plate_height`).
    pub size: (i32, i32, i32),
    /// The printable area bounding box before the plate offset (`m_shape`).
    pub shape: ([f64; 2], [f64; 2]),
    /// Instances outside the plate (`instance_outside_set`).
    pub outside: Vec<(usize, usize)>,
    /// `PartPlate::has_plate_settings` (`PartPlate.cpp:2734`): bed type, print sequence,
    /// first/other-layers sequences or spiral mode is set on the plate.
    pub has_plate_settings: bool,
    /// `PartPlate::get_imex_mode`: the plate's stored mode (`"primary"` when absent), kept for save.
    pub imex_mode: String,
    /// `PartPlate::get_imex_head_filament_map`: the plate's stored map string, empty when absent.
    pub imex_head_filament_map: String,
}

/// One `GLCanvas3D.cpp:3647-3661` prime-tower relocation notice, queued for the web layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TowerMoveNotice {
    /// 1-based plate number (`plate_id + 1`).
    pub plate: u32,
    pub overlaps_objects: bool,
}
