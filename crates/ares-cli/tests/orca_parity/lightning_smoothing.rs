//! OrcaSlicer 2.5.0 `FillLightning.cpp:25–46` caps branch rounding by
//! half the spacing for one line and half the width for multiple lines.

use super::sparse_infill_smoothing::{compare_direct, compare_resaved, witness};

const GROUP: &str = "lightning";

witness!(low, "lightning", "1", "10%");
witness!(half, "lightning", "1", "50%");
witness!(maximum, "lightning", "1", "100%");
witness!(multiline, "lightning", "2", "50%");
witness!(
    coarse_resolution,
    "lightning",
    "1",
    "50%",
    "--resolution",
    "0.04"
);
