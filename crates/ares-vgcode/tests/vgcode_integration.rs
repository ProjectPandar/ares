#[path = "color_print.rs"]
mod color_print;
#[cfg(feature = "ares-core-convert")]
#[path = "color_print_legend.rs"]
mod color_print_legend;
#[cfg(feature = "ares-core-convert")]
#[path = "convert.rs"]
mod convert;
#[cfg(feature = "ares-core-convert")]
#[path = "filament_legend.rs"]
mod filament_legend;
#[path = "joints_bias_and_palettes.rs"]
mod joints_bias_and_palettes;
#[path = "layer_lookup_and_duration.rs"]
mod layer_lookup_and_duration;
#[path = "layers_colorprint.rs"]
mod layers_colorprint;
#[path = "range_safety_and_dim_projection.rs"]
mod range_safety_and_dim_projection;
#[path = "translucent_and_dim_layers.rs"]
mod translucent_and_dim_layers;
#[path = "viewer_lifecycle_and_queries.rs"]
mod viewer_lifecycle_and_queries;
#[path = "visibility_equivalence.rs"]
mod visibility_equivalence;

#[path = "toolpaths_obj.rs"]
mod toolpaths_obj;
