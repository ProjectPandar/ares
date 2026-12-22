use crate::Transform3d;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EmbossShape {
    pub(crate) scale: f64,
    pub(crate) is_healed: bool,
    pub(crate) depth: f64,
    pub(crate) use_surface: bool,
    pub(crate) fix_3mf_tr: Option<Transform3d>,
    pub(crate) svg_file: Option<SvgFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SvgFile {
    pub(crate) path: String,
    pub(crate) path_in_3mf: String,
    pub(crate) file_data: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextConfiguration {
    pub(crate) style: EmbossStyle,
    pub(crate) text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EmbossStyle {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) kind: EmbossStyleType,
    pub(crate) prop: FontProp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmbossStyleType {
    Undefined,
    FilePath,
    WxWinFontDescr,
    WxLinFontDescr,
    WxMacFontDescr,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FontProp {
    pub(crate) char_gap: Option<i32>,
    pub(crate) line_gap: Option<i32>,
    pub(crate) boldness: Option<f32>,
    pub(crate) skew: Option<f32>,
    pub(crate) collection_number: Option<u32>,
    pub(crate) per_glyph: bool,
    pub(crate) align: (HorizontalAlign, VerticalAlign),
    pub(crate) size_in_mm: f32,
    pub(crate) family: Option<String>,
    pub(crate) face_name: Option<String>,
    pub(crate) style: Option<String>,
    pub(crate) weight: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HorizontalAlign {
    Left,
    Center,
    Right,
    Undefined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VerticalAlign {
    Top,
    Center,
    Bottom,
    Undefined,
}
