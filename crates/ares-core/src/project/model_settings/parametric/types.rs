use serde::{Deserialize, Serialize};

use crate::Transform3d;

#[derive(Clone, Debug, PartialEq)]
pub struct EmbossShape {
    pub scale: f64,
    pub is_healed: bool,
    pub depth: f64,
    pub use_surface: bool,
    pub fix_3mf_tr: Option<Transform3d>,
    pub svg_file: Option<SvgFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgFile {
    pub path: String,
    pub path_in_3mf: String,
    pub file_data: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextConfiguration {
    pub style: EmbossStyle,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbossStyle {
    pub name: String,
    pub path: String,
    pub kind: EmbossStyleType,
    pub prop: FontProp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EmbossStyleType {
    Undefined,
    FilePath,
    WxWinFontDescr,
    WxLinFontDescr,
    WxMacFontDescr,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontProp {
    pub char_gap: Option<i32>,
    pub line_gap: Option<i32>,
    pub boldness: Option<f32>,
    pub skew: Option<f32>,
    pub collection_number: Option<u32>,
    pub per_glyph: bool,
    pub align: (HorizontalAlign, VerticalAlign),
    pub size_in_mm: f32,
    pub family: Option<String>,
    pub face_name: Option<String>,
    pub style: Option<String>,
    pub weight: Option<String>,
}

impl Default for FontProp {
    fn default() -> Self {
        Self {
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            collection_number: None,
            per_glyph: false,
            align: (HorizontalAlign::Center, VerticalAlign::Center),
            size_in_mm: 10.0,
            family: None,
            face_name: None,
            style: None,
            weight: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HorizontalAlign {
    Left,
    Center,
    Right,
    Undefined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerticalAlign {
    Top,
    Center,
    Bottom,
    Undefined,
}
