//! OrcaSlicer 2.5.0 `FillConcentric.cpp:59–80` rounds closed rings before
//! union and keeps a sharp corner when a chord sample leaves the region.

use super::sparse_infill_smoothing::{compare_direct, compare_resaved, witness};

const GROUP: &str = "concentric";

witness!(low, "concentric", "1", "10%");
witness!(half, "concentric", "1", "50%");
witness!(maximum, "concentric", "1", "100%");
witness!(multiline, "concentric", "2", "50%");
witness!(
    coarse_resolution,
    "concentric",
    "1",
    "50%",
    "--resolution",
    "0.04"
);
witness!(separated, "concentric", "3", "50%", "--separated-infills=1");

#[path = "concentric_bottom_flow_ratio.rs"]
mod concentric_bottom_flow_ratio;
