// Ports rendering-neutral data from AGPL-licensed OrcaSlicer `src/libvgcode/include/GCodeInputData.hpp` and `include/ColorPrint.hpp`.

use crate::{PaletteWithAlpha, PathVertex, TimeMode};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GCodeInputData {
    pub spiral_vase_mode: bool,
    pub vertices: Vec<PathVertex>,
    pub tools_colors: PaletteWithAlpha,
    pub color_print_colors: PaletteWithAlpha,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorPrint {
    pub extruder_id: u8,
    pub color_id: u8,
    pub layer_id: u32,
    pub times: [f32; TimeMode::COUNT],
}

impl Default for ColorPrint {
    fn default() -> Self {
        Self {
            extruder_id: 0,
            color_id: 0,
            layer_id: 0,
            times: [0.0; TimeMode::COUNT],
        }
    }
}
