//! CLI flush-matrix preparation and the shared matrix interface.
//! Upstream sources: OrcaSlicer.cpp:3851–4023 and Plater.cpp:1251–1314.

mod calculation;
mod context;
mod lookup;
mod palette;
mod preparation;
mod table;

pub(crate) use calculation::{initialize_nozzle, initialize_slot};
pub(crate) use context::PreparationContext;
pub(crate) use lookup::FlushTable;
pub(crate) use palette::{saved_project_mapping_events, saved_project_palette_events};
pub(crate) use preparation::{
    palette_warning, prepare, prepare_palette, prepare_stl_settings_export, rebuild_matrix,
    recoloured,
};
pub(crate) use table::{MAX_FLUSH_VOLUME, default_matrix, min_flush_volume};
