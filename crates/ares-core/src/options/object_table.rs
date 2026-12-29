//! Object/Part Parameter Table columns and `SettingsFactory` category lists.
//!
//! Upstream: `GUI_ObjectTable.hpp` (`ObjectGridTable::GridColType`,
//! `ObjectGridCol`), `GUI_ObjectTable.cpp:1876-1979` (`init_cols`), and
//! `GUI_Factories.cpp:105-201` (`OBJECT_CATEGORY_SETTINGS`,
//! `PART_CATEGORY_SETTINGS`), `:222-292` (`get_visible_options`,
//! `get_all_visible_options`).

use serde::Serialize;

pub mod categories;
pub use categories::{object_table_key, part_table_key};

pub const CATEGORY_ALL: &str = "All";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectTableColumnType {
    Bool,
    String,
    Enum,
    Int,
    Float,
    Percent,
}

/// The 16 visible columns: `init_cols` (`GUI_ObjectTable.cpp:1876-1979`)
/// without the two zero-width columns `printable_reset` and `extruder_reset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectTableColumn {
    Printable,
    PlateIndex,
    Name,
    Filament,
    LayerHeight,
    LayerHeightReset,
    WallLoops,
    WallLoopsReset,
    SparseInfillDensity,
    FillDensityReset,
    EnableSupport,
    SupportReset,
    BrimType,
    BrimTypeReset,
    OuterWallSpeed,
    OuterWallSpeedReset,
}

impl ObjectTableColumn {
    pub const ALL: [Self; 16] = [
        Self::Printable,
        Self::PlateIndex,
        Self::Name,
        Self::Filament,
        Self::LayerHeight,
        Self::LayerHeightReset,
        Self::WallLoops,
        Self::WallLoopsReset,
        Self::SparseInfillDensity,
        Self::FillDensityReset,
        Self::EnableSupport,
        Self::SupportReset,
        Self::BrimType,
        Self::BrimTypeReset,
        Self::OuterWallSpeed,
        Self::OuterWallSpeedReset,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&column| column == self).unwrap()
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.key() == key)
    }

    /// Column key in `ObjectGridCol`; the hidden reset columns are omitted.
    pub fn key(self) -> &'static str {
        match self {
            Self::Printable => "printable",
            Self::PlateIndex => "plate_index",
            Self::Name => "name",
            Self::Filament => "extruder",
            Self::LayerHeight => "layer_height",
            Self::LayerHeightReset => "layer_height_reset",
            Self::WallLoops => "wall_loops",
            Self::WallLoopsReset => "wall_loops_reset",
            Self::SparseInfillDensity => "sparse_infill_density",
            Self::FillDensityReset => "fill_density_reset",
            Self::EnableSupport => "enable_support",
            Self::SupportReset => "support_reset",
            Self::BrimType => "brim_type",
            Self::BrimTypeReset => "brim_type_reset",
            Self::OuterWallSpeed => "outer_wall_speed",
            Self::OuterWallSpeedReset => "outer_wall_speed_reset",
        }
    }

    /// Header shown above the value column (`ObjectTablePanel::load_data`, `:2933-2958`).
    /// `wxGridCellFloatRenderer(6, decimals)` for numeric columns.
    pub fn decimals(self) -> Option<u8> {
        match self {
            Self::OuterWallSpeed | Self::OuterWallSpeedReset => Some(0),
            Self::SparseInfillDensity | Self::FillDensityReset => Some(1),
            Self::LayerHeight | Self::LayerHeightReset => Some(2),
            _ => None,
        }
    }

    pub fn header(self) -> &'static str {
        match self {
            Self::Printable => "Printable",
            Self::PlateIndex => "Plate \u{2191}\u{2193}",
            Self::Name => "Name \u{2191}\u{2193}",
            Self::Filament => "Filament \u{2191}\u{2193}",
            Self::LayerHeight => "Layer height",
            Self::WallLoops => "Wall loops",
            Self::SparseInfillDensity => "Infill density(%)",
            Self::EnableSupport => "Support",
            Self::BrimType => "Brim",
            Self::OuterWallSpeed => "Outer wall speed",
            _ => "",
        }
    }

    pub fn value_type(self) -> ObjectTableColumnType {
        match self {
            Self::Printable | Self::EnableSupport | Self::SupportReset => {
                ObjectTableColumnType::Bool
            }
            Self::PlateIndex | Self::Name => ObjectTableColumnType::String,
            Self::Filament | Self::BrimType | Self::BrimTypeReset => ObjectTableColumnType::Enum,
            Self::LayerHeight
            | Self::LayerHeightReset
            | Self::OuterWallSpeed
            | Self::OuterWallSpeedReset => ObjectTableColumnType::Float,
            Self::WallLoops | Self::WallLoopsReset => ObjectTableColumnType::Int,
            Self::SparseInfillDensity | Self::FillDensityReset => ObjectTableColumnType::Percent,
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::Printable | Self::PlateIndex | Self::Name | Self::Filament => CATEGORY_ALL,
            Self::LayerHeight | Self::LayerHeightReset => "Quality",
            Self::WallLoops
            | Self::WallLoopsReset
            | Self::SparseInfillDensity
            | Self::FillDensityReset => "Strength",
            Self::EnableSupport | Self::SupportReset | Self::BrimType | Self::BrimTypeReset => {
                "Support"
            }
            Self::OuterWallSpeed | Self::OuterWallSpeedReset => "Speed",
        }
    }

    pub fn object_only(self) -> bool {
        matches!(
            self,
            Self::Printable
                | Self::PlateIndex
                | Self::LayerHeight
                | Self::LayerHeightReset
                | Self::EnableSupport
                | Self::SupportReset
                | Self::BrimType
                | Self::BrimTypeReset
        )
    }

    pub fn icon(self) -> bool {
        matches!(
            self,
            Self::LayerHeightReset
                | Self::WallLoopsReset
                | Self::FillDensityReset
                | Self::SupportReset
                | Self::BrimTypeReset
                | Self::OuterWallSpeedReset
        )
    }

    pub fn editable(self) -> bool {
        !self.icon() && self != Self::PlateIndex
    }

    /// `ObjectGridCol::b_from_config`.
    pub fn from_config(self) -> bool {
        matches!(
            self,
            Self::Filament
                | Self::LayerHeight
                | Self::WallLoops
                | Self::SparseInfillDensity
                | Self::EnableSupport
                | Self::BrimType
                | Self::OuterWallSpeed
        )
    }

    /// The value column a reset icon resets, else itself.
    pub fn value_column(self) -> Self {
        match self {
            Self::LayerHeightReset => Self::LayerHeight,
            Self::WallLoopsReset => Self::WallLoops,
            Self::FillDensityReset => Self::SparseInfillDensity,
            Self::SupportReset => Self::EnableSupport,
            Self::BrimTypeReset => Self::BrimType,
            Self::OuterWallSpeedReset => Self::OuterWallSpeed,
            column => column,
        }
    }

    /// Config key for a value column, or the reset column's target key.
    pub fn config_key(self) -> Option<&'static str> {
        match self.value_column() {
            Self::Filament => Some("extruder"),
            Self::LayerHeight => Some("layer_height"),
            Self::WallLoops => Some("wall_loops"),
            Self::SparseInfillDensity => Some("sparse_infill_density"),
            Self::EnableSupport => Some("enable_support"),
            Self::BrimType => Some("brim_type"),
            Self::OuterWallSpeed => Some("outer_wall_speed"),
            _ => None,
        }
    }

    /// `init_cols` Brim choices (`GUI_ObjectTable.cpp:1954-1961`).
    pub fn brim_choices() -> [&'static str; 7] {
        [
            "Auto",
            "Mouse ear",
            "Painted",
            "Outer brim only",
            "Inner brim only",
            "Outer and inner brim",
            "No-brim",
        ]
    }

    pub fn brim_values() -> [&'static str; 7] {
        [
            "auto_brim",
            "brim_ears",
            "painted",
            "outer_only",
            "inner_only",
            "outer_and_inner",
            "no_brim",
        ]
    }
}
