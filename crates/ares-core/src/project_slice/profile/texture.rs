use crate::SliceError;

use super::super::{layers::generate_layer_pairs, parameters::SlicingParameters};

const WIDTH: usize = 1024;
const PALETTE: [[f64; 3]; 8] = [
    [26.0, 152.0, 80.0],
    [102.0, 189.0, 99.0],
    [166.0, 217.0, 106.0],
    [217.0, 241.0, 235.0],
    [254.0, 230.0, 235.0],
    [253.0, 174.0, 97.0],
    [244.0, 109.0, 67.0],
    [215.0, 48.0, 39.0],
];

/// Colors for the realized object layers, packed in Z order.
pub struct LayerHeightTexture {
    pub cells: usize,
    /// The striped level followed by the plain-color level.
    pub levels: [LayerHeightTextureLevel; 2],
}

/// RGBA rows starting at the bottom of the object.
pub struct LayerHeightTextureLevel {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Ports `Slicing.cpp:916–1026` with unused trailing rows omitted.
pub(super) fn generate_layer_height_texture(
    slicing: &SlicingParameters,
    profile: &[f64],
) -> Result<LayerHeightTexture, SliceError> {
    let layers = generate_layer_pairs(slicing, profile)?;
    let top = slicing.object_print_z_max - slicing.object_print_z_min;
    if !top.is_finite() || top <= 0.0 || slicing.min_layer_height <= 0.0 {
        return Err(SliceError::InvalidInput(
            "invalid layer height texture dimensions".into(),
        ));
    }
    let cells =
        ((16.0 * (top / slicing.min_layer_height)).ceil() as usize).clamp(4, (WIDTH - 1) * WIDTH);
    let mut detail = LayerHeightTextureLevel::new(WIDTH, cells);
    let plain_cells = (cells / 2).min((WIDTH / 2 - 1) * (WIDTH / 2));
    let mut plain = LayerHeightTextureLevel::new(WIDTH / 2, plain_cells);
    let nominal = slicing.layer_height;
    let scale = 2.0 * (slicing.max_layer_height - nominal).max(nominal - slicing.min_layer_height);
    let scale = if scale == 0.0 { nominal } else { scale };
    for layer in layers {
        let thickness = layer.hi - layer.lo;
        let center = 0.5 * (layer.lo + layer.hi);
        let hi = layer.hi.min(top);
        let index = (0.5 * scale + (thickness - nominal)) * (PALETTE.len() - 1) as f64 / scale;
        let low = (index.floor() as usize).min(PALETTE.len() - 1);
        let high = (low + 1).min(PALETTE.len() - 1);
        let t = index - low as f64;
        let color = std::array::from_fn(|i| (1.0 - t) * PALETTE[low][i] + t * PALETTE[high][i]);
        let cell_to_z = top / (cells - 1) as f64;
        detail.paint((cells, top), layer.lo..=hi, color, |cell| {
            (std::f64::consts::PI * 0.7 * (center - cell_to_z * cell as f64) / thickness).cos()
        });
        plain.paint((plain_cells, top), layer.lo..=hi, color, |_| 1.0);
    }
    Ok(LayerHeightTexture {
        cells,
        levels: [detail, plain],
    })
}

impl LayerHeightTextureLevel {
    fn new(width: usize, cells: usize) -> Self {
        let height = cells.div_ceil(width - 1);
        Self {
            width,
            height,
            rgba: vec![0; width * height * 4],
        }
    }

    fn paint(
        &mut self,
        (cells, top): (usize, f64),
        z: std::ops::RangeInclusive<f64>,
        color: [f64; 3],
        intensity: impl Fn(usize) -> f64,
    ) {
        let z_to_cell = (cells - 1) as f64 / top;
        let first = ((*z.start() * z_to_cell).ceil() as usize).min(cells - 1);
        let last = ((*z.end() * z_to_cell).floor() as usize).min(cells - 1);
        for cell in first..=last {
            let col = cell % (self.width - 1);
            let row = cell / (self.width - 1);
            let offset = 4 * (row * self.width + col);
            let shade = intensity(cell);
            let [r, g, b] = color.map(|channel| (shade * channel + 0.5).floor() as u8);
            let pixel = [r, g, b, 255];
            self.rgba[offset..offset + 4].copy_from_slice(&pixel);
            if col == 0 && row != 0 {
                self.rgba[offset - 4..offset].copy_from_slice(&pixel);
            }
        }
    }
}
