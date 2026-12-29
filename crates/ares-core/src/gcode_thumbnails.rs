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
pub(crate) use png::{encode, encode_saved_preview};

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
    parse_thumbnail_entries(thumbnails, default_extension).collect()
}

/// The load error of a thumbnail list with bad entries (`PrintConfig.cpp:10058-10064`): it names
/// every kind of error in the list (`GCode/Thumbnails.cpp:609-621`).
pub(crate) fn thumbnail_load_error(
    thumbnails: &str,
    default_extension: Option<&str>,
) -> Option<String> {
    let errors = parse_thumbnail_entries(thumbnails, default_extension)
        .filter_map(Result::err)
        .collect::<Vec<_>>();
    if errors.is_empty() {
        return None;
    }
    let reasons = [
        ThumbnailParseError::InvalidValue,
        ThumbnailParseError::OutOfRange,
        ThumbnailParseError::InvalidExtension,
    ]
    .into_iter()
    .filter(|error| errors.contains(error))
    .map(|error| format!("\n - {}", thumbnail_error_string(error)))
    .collect::<String>();
    Some(format!(
        "\nInvalid value provided for parameter thumbnails: {thumbnails}{reasons}"
    ))
}

fn parse_thumbnail_entries(
    thumbnails: &str,
    default_extension: Option<&str>,
) -> impl Iterator<Item = Result<GCodeThumbnailDefinition, ThumbnailParseError>> {
    let default_format = default_extension
        .and_then(GCodeThumbnailFormat::from_str)
        .unwrap_or(GCodeThumbnailFormat::Png);
    thumbnails
        .split_terminator(',')
        .map(move |entry| parse_thumbnail_entry(entry, default_format))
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
    if value.is_empty() {
        return Err(ThumbnailParseError::InvalidValue);
    }
    // Thumbnails.cpp:546-594 streams a double: the numeric prefix is read,
    // any trailing text after it is ignored, and text without a number is zero.
    let bytes = value.as_bytes();
    let mut start = 0;
    while bytes.get(start).is_some_and(u8::is_ascii_whitespace) {
        start += 1;
    }
    let mut end = start;
    if bytes
        .get(end)
        .is_some_and(|byte| matches!(byte, b'+' | b'-'))
    {
        end += 1;
    }
    let integer_start = end;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let mut has_digit = end != integer_start;
    if bytes.get(end) == Some(&b'.') {
        end += 1;
        let fraction_start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        has_digit |= end != fraction_start;
    }
    if !has_digit {
        return Err(ThumbnailParseError::OutOfRange);
    }
    if bytes
        .get(end)
        .is_some_and(|byte| matches!(byte, b'e' | b'E'))
    {
        end += 1;
        if bytes
            .get(end)
            .is_some_and(|byte| matches!(byte, b'+' | b'-'))
        {
            end += 1;
        }
        let exponent_start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if end == exponent_start {
            return Err(ThumbnailParseError::OutOfRange);
        }
    }
    let value = value[start..end]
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
