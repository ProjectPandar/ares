mod btt;
mod colpic;
mod data;
mod export;
mod jpg;
mod png;
mod qoi;
mod render;
pub use data::ThumbnailData;
pub(crate) use export::{append, append_rendered};
pub(crate) use png::encode_saved_preview;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum GCodeThumbnailFormat {
    #[serde(rename = "PNG")]
    Png,
    #[serde(rename = "JPG")]
    Jpg,
    #[serde(rename = "QOI")]
    Qoi,
    #[serde(rename = "BTT_TFT")]
    BttTft,
    #[serde(rename = "COLPIC")]
    ColPic,
}

impl GCodeThumbnailFormat {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpg => "JPG",
            Self::Qoi => "QOI",
            Self::BttTft => "BTT_TFT",
            Self::ColPic => "COLPIC",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GCodeThumbnailDefinition {
    pub format: GCodeThumbnailFormat,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbnailParseError {
    InvalidValue,
    OutOfRange,
    InvalidExtension,
}

pub fn parse_thumbnail_definitions(
    thumbnails: &str,
    default_extension: Option<&str>,
) -> Result<Vec<GCodeThumbnailDefinition>, ThumbnailParseError> {
    if thumbnails.is_empty() {
        return Ok(Vec::new());
    }

    let default_format = default_extension
        .and_then(GCodeThumbnailFormat::from_str)
        .unwrap_or(GCodeThumbnailFormat::Png);
    thumbnails
        .split(',')
        .map(|entry| parse_thumbnail_entry(entry, default_format))
        .collect()
}

impl GCodeThumbnailFormat {
    fn from_str(format: &str) -> Option<Self> {
        match format.to_ascii_uppercase().as_str() {
            "PNG" => Some(Self::Png),
            "JPG" => Some(Self::Jpg),
            "QOI" => Some(Self::Qoi),
            "BTT_TFT" => Some(Self::BttTft),
            "COLPIC" => Some(Self::ColPic),
            _ => None,
        }
    }

    pub(crate) fn parse_extension(
        suffix: &str,
        default_format: Self,
    ) -> Result<Self, ThumbnailParseError> {
        // Thumbnails.cpp uses '/' as the delimiter for the extension token.
        let token = suffix.split_once('/').map_or(suffix, |(token, _)| token);
        if token.is_empty() {
            Ok(default_format)
        } else {
            Self::from_str(token).ok_or(ThumbnailParseError::InvalidExtension)
        }
    }
}

fn parse_thumbnail_entry(
    entry: &str,
    default_format: GCodeThumbnailFormat,
) -> Result<GCodeThumbnailDefinition, ThumbnailParseError> {
    let (width, rest) = entry
        .split_once('x')
        .ok_or(ThumbnailParseError::InvalidValue)?;
    let (height, extension) = rest.split_once('/').unwrap_or((rest, ""));
    let width = parse_dimension(width)?;
    let height = parse_dimension(height)?;
    let format = GCodeThumbnailFormat::parse_extension(extension, default_format)?;
    Ok(GCodeThumbnailDefinition {
        format,
        width,
        height,
    })
}

fn parse_dimension(value: &str) -> Result<f64, ThumbnailParseError> {
    let value = value
        .trim()
        .parse::<f64>()
        .map_err(|_| ThumbnailParseError::InvalidValue)?;
    if value.is_finite() && value > 0.0 && value < 1000.0 {
        Ok(value)
    } else {
        Err(ThumbnailParseError::OutOfRange)
    }
}

pub const fn thumbnail_error_string(error: ThumbnailParseError) -> &'static str {
    match error {
        ThumbnailParseError::InvalidValue => {
            "Invalid input format. Expected vector of dimensions in the following format: \"XxY/EXT, XxY/EXT, ...\""
        }
        ThumbnailParseError::OutOfRange => "Input value is out of range",
        ThumbnailParseError::InvalidExtension => "Some extension in the input is invalid",
    }
}
