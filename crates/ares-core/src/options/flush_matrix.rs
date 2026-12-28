//! CLI flush-matrix preparation and the shared matrix interface.
//! Upstream sources: OrcaSlicer.cpp:3851–4023 and Plater.cpp:1251–1314.

mod calculation;
mod context;
mod preparation;
mod table;

pub(crate) use calculation::initialize_slot;
pub(crate) use context::PreparationContext;

/// Optional prepared flush-matrix context paired with the overrides that feed it.
pub(crate) type Prepared<'a> = Option<(&'a PreparationContext, &'a crate::ConfigOverrides)>;
pub(crate) use preparation::{
    prepare, prepare_palette, prepare_stl_settings_export, rebuild_matrix, recoloured,
};
pub(crate) use table::{MAX_FLUSH_VOLUME, default_matrix, min_flush_volume};
