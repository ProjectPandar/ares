//! Raw rendered plate pictures supplied by a GUI before a project export.

use crate::ThumbnailData;

/// One plate's four 512x512 bottom-up RGBA renders (`PartPlate.hpp:433-434`).
#[derive(Clone, Debug)]
pub struct PlatePictureSet {
    pub plate: u32,
    pub primary: ThumbnailData,
    pub no_light: ThumbnailData,
    pub top: ThumbnailData,
    pub pick: ThumbnailData,
}

/// Every plate's rendered pictures, in plate order, or none when WebGL could not render them.
#[derive(Clone, Debug, Default)]
pub struct PlatePictures {
    pub plates: Vec<PlatePictureSet>,
}
