//! Bed Shape dialog model (`BedShapeDialog.cpp`, `2DBed.cpp`).
//!
//! The shared `BuildVolume` classification lives in [`classify`] and is also
//! used by the print-volume gate. The STL contour and file suffix checks are
//! shared with the printer-creation dialog (TODO 732 slice 8).

pub(crate) mod classify;
mod fields;
mod stl;

use serde::{Deserialize, Serialize};

use classify::{BedShape as ClassifiedBed, circle_diameter, classify, extents};
use fields::{
    RECT_ORIGIN_MAX, RECT_ORIGIN_MIN, RECT_SIZE_MAX, RECT_SIZE_MIN, format_double,
    format_point_coordinate, parse_decimal, parse_diameter_field, parse_point_field,
};

pub use stl::{
    BED_FILE_MAX_BYTES, BED_FILE_MAX_SIZE_MB, bed_file_size_message, bed_file_too_large,
    bed_model_suffix_valid, bed_stl_contour, bed_texture_suffix_valid,
};

/// `BedShape::PageType` (`BedShapeDialog.cpp:101-127`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BedShapePage {
    Rectangle,
    Circle,
    Custom,
}

impl BedShapePage {
    /// `BedShape::get_name` (`BedShapeDialog.cpp:101-113`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangular",
            Self::Circle => "Circular",
            Self::Custom => "Custom",
        }
    }
}

/// Typed file errors with the exact original dialog texts
/// (`BedShapeDialog.cpp:610-686`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BedShapeFileError {
    InvalidFormat,
    InvalidModel,
    NoGeometry,
    DisjointAreas,
}

impl BedShapeFileError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidFormat => "Invalid file format.",
            Self::InvalidModel => "Error: invalid model",
            Self::NoGeometry => "The selected file contains no geometry.",
            Self::DisjointAreas => {
                "The selected file contains several disjointed areas. This is not supported."
            }
        }
    }
}

/// Numeric field validation messages (`Field.cpp:2908-2920,475-563`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BedShapeFieldError {
    InvalidNumeric,
    OutOfRange,
    NotPercentage,
}

impl BedShapeFieldError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidNumeric => "Invalid numeric.",
            Self::OutOfRange => "Value is out of range.",
            Self::NotPercentage => "Diameter can\u{2019}t be a percentage",
        }
    }
}

/// The three values `TabPrinter::create_bed_shape_widget` writes on OK
/// (`Tab.cpp:8770-8782`), only when the shape is non-empty.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BedShapeAccept {
    pub printable_area: Vec<[f64; 2]>,
    pub bed_custom_texture: String,
    pub bed_custom_model: String,
}

/// Serialized dialog state. Text fields keep the shown strings; `texture` and
/// `model` are empty when the upstream `NONE` sentinel is active.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BedShapeDialog {
    page: BedShapePage,
    rect_size_text: [String; 2],
    rect_origin_text: [String; 2],
    diameter_text: String,
    texture: String,
    model: String,
    loaded_shape: Vec<[f64; 2]>,
    shape: Vec<[f64; 2]>,
}

impl BedShapeDialog {
    /// `BedShapePanel::build_panel` + `set_shape` (`BedShapeDialog.cpp:214-301,494-505`).
    pub fn new(points: &[[f64; 2]], texture: &str, model: &str) -> Self {
        let mut ccw = points.to_vec();
        if signed_area(&ccw) < 0.0 {
            ccw.reverse();
        }
        let points2: Vec<crate::Point2d> =
            ccw.iter().map(|&[x, y]| crate::Point2d { x, y }).collect();
        let classification = classify(&points2);
        let page = match classification {
            ClassifiedBed::Circle(_) => BedShapePage::Circle,
            ClassifiedBed::Convex { .. } | ClassifiedBed::Custom { .. } => BedShapePage::Custom,
            ClassifiedBed::Rectangle { .. } | ClassifiedBed::Invalid => BedShapePage::Rectangle,
        };
        let mut dialog = Self {
            page,
            rect_size_text: ["200".to_owned(), "200".to_owned()],
            rect_origin_text: ["0".to_owned(), "0".to_owned()],
            diameter_text: "200".to_owned(),
            texture: texture.to_owned(),
            model: model.to_owned(),
            loaded_shape: Vec::new(),
            shape: ccw.clone(),
        };
        if matches!(
            classification,
            ClassifiedBed::Convex { .. } | ClassifiedBed::Custom { .. }
        ) {
            dialog.loaded_shape = ccw;
        }
        match &classification {
            ClassifiedBed::Circle(circle) => {
                dialog.diameter_text = format_double(circle_diameter(circle));
            }
            ClassifiedBed::Convex { .. } | ClassifiedBed::Custom { .. } => {}
            ClassifiedBed::Rectangle { .. } | ClassifiedBed::Invalid => {
                let (min, max) = extents(&points2);
                dialog.rect_size_text = [
                    format_point_coordinate(max[0] - min[0]),
                    format_point_coordinate(max[1] - min[1]),
                ];
                dialog.rect_origin_text = [
                    format_point_coordinate(-min[0]),
                    format_point_coordinate(-min[1]),
                ];
            }
        }
        dialog.update_shape();
        dialog
    }

    pub fn page(&self) -> BedShapePage {
        self.page
    }

    pub fn page_name(&self) -> &'static str {
        self.page.name()
    }

    pub fn rect_size_text(&self) -> &[String; 2] {
        &self.rect_size_text
    }

    pub fn rect_origin_text(&self) -> &[String; 2] {
        &self.rect_origin_text
    }

    pub fn diameter_text(&self) -> &str {
        &self.diameter_text
    }

    pub fn texture(&self) -> &str {
        &self.texture
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn loaded_shape(&self) -> &[[f64; 2]] {
        &self.loaded_shape
    }

    pub fn shape(&self) -> &[[f64; 2]] {
        &self.shape
    }

    /// Combo selection change (`BedShapeDialog.cpp:238-246`).
    pub fn set_page(&mut self, page: BedShapePage) {
        self.page = page;
        self.update_shape();
    }

    /// `PointCtrl` edit of the rectangle Size pair.
    pub fn set_rect_size(&mut self, x: &str, y: &str) -> Option<BedShapeFieldError> {
        self.set_rect_pair(true, x, y)
    }

    /// `PointCtrl` edit of the rectangle Origin pair.
    pub fn set_rect_origin(&mut self, x: &str, y: &str) -> Option<BedShapeFieldError> {
        self.set_rect_pair(false, x, y)
    }

    fn set_rect_pair(&mut self, size: bool, x: &str, y: &str) -> Option<BedShapeFieldError> {
        let (texts, min, max) = if size {
            (&self.rect_size_text, RECT_SIZE_MIN, RECT_SIZE_MAX)
        } else {
            (&self.rect_origin_text, RECT_ORIGIN_MIN, RECT_ORIGIN_MAX)
        };
        let previous = [
            parse_decimal(&texts[0]).unwrap_or(0.0),
            parse_decimal(&texts[1]).unwrap_or(0.0),
        ];
        let (error, next_texts, _) = parse_point_field(x, y, previous, min, max);
        if size {
            self.rect_size_text = next_texts;
        } else {
            self.rect_origin_text = next_texts;
        }
        self.update_shape();
        error
    }

    /// `TextCtrl` coFloat edit of the circle Diameter.
    pub fn set_diameter(&mut self, text: &str) -> Option<BedShapeFieldError> {
        let previous = parse_decimal(&self.diameter_text).unwrap_or(0.0);
        let (error, next_text, _) = parse_diameter_field(text, previous);
        self.diameter_text = next_text;
        self.update_shape();
        error
    }

    /// `BedShapePanel::load_stl` (`BedShapeDialog.cpp:610-648`).
    pub fn load_stl(&mut self, filename: &str, bytes: &[u8]) -> Result<(), BedShapeFileError> {
        if !bed_model_suffix_valid(filename) {
            return Err(BedShapeFileError::InvalidFormat);
        }
        let points = bed_stl_contour(bytes)?;
        self.loaded_shape = points;
        self.update_shape();
        Ok(())
    }

    /// `BedShapePanel::load_texture` (`BedShapeDialog.cpp:650-668`): clears
    /// the choice before the suffix check, so a rejected file clears it too.
    pub fn load_texture(&mut self, value: &str) -> Result<(), BedShapeFileError> {
        self.texture.clear();
        if !bed_texture_suffix_valid(value) {
            return Err(BedShapeFileError::InvalidFormat);
        }
        self.texture = value.to_owned();
        self.update_shape();
        Ok(())
    }

    /// `BedShapePanel::load_model` (`BedShapeDialog.cpp:670-686`).
    pub fn load_model(&mut self, value: &str) -> Result<(), BedShapeFileError> {
        self.model.clear();
        if !bed_model_suffix_valid(value) {
            return Err(BedShapeFileError::InvalidFormat);
        }
        self.model = value.to_owned();
        self.update_shape();
        Ok(())
    }

    pub fn remove_texture(&mut self) {
        self.texture.clear();
        self.update_shape();
    }

    pub fn remove_model(&mut self) {
        self.model.clear();
        self.update_shape();
    }

    /// `BedShapePanel::update_shape` (`BedShapeDialog.cpp:547-604`).
    pub fn update_shape(&mut self) {
        match self.page {
            BedShapePage::Rectangle => {
                let Some(x) = parse_decimal(&self.rect_size_text[0]) else {
                    return;
                };
                let Some(y) = parse_decimal(&self.rect_size_text[1]) else {
                    return;
                };
                let Some(dx) = parse_decimal(&self.rect_origin_text[0]) else {
                    return;
                };
                let Some(dy) = parse_decimal(&self.rect_origin_text[1]) else {
                    return;
                };
                if x == 0.0 || y == 0.0 {
                    return;
                }
                self.shape = vec![[-dx, -dy], [x - dx, -dy], [x - dx, y - dy], [-dx, y - dy]];
            }
            BedShapePage::Circle => {
                let Some(diameter) = parse_decimal(&self.diameter_text) else {
                    return;
                };
                if diameter == 0.0 {
                    return;
                }
                let radius = diameter / 2.0;
                let twopi = 2.0 * std::f64::consts::PI;
                let edges = 72;
                self.shape = (1..=edges)
                    .map(|i| {
                        let angle = i as f64 * twopi / edges as f64;
                        [radius * angle.cos(), radius * angle.sin()]
                    })
                    .collect();
            }
            BedShapePage::Custom => self.shape.clone_from(&self.loaded_shape),
        }
    }

    /// Dialog OK (`Tab.cpp:8770-8782`): `None` when the shape is empty.
    pub fn accept(&self) -> Option<BedShapeAccept> {
        if self.shape.is_empty() {
            return None;
        }
        Some(BedShapeAccept {
            printable_area: self.shape.clone(),
            bed_custom_texture: self.texture.clone(),
            bed_custom_model: self.model.clone(),
        })
    }
}

fn signed_area(points: &[[f64; 2]]) -> f64 {
    let Some(&(mut previous)) = points.last() else {
        return 0.0;
    };
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for &current in points {
        sum += previous[0] * current[1] - previous[1] * current[0];
        previous = current;
    }
    0.5 * sum
}
