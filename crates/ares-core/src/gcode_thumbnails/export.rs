use super::{
    GCodeThumbnailDefinition, GCodeThumbnailFormat, ThumbnailData, render, thumbnail_error_string,
};
use crate::{CancelToken, Project, ProjectSettings, SliceError};

fn definitions(value: &str) -> Result<Vec<GCodeThumbnailDefinition>, SliceError> {
    crate::options::parse_loaded_thumbnail_definitions(value, None).map_err(|error| {
        SliceError::InvalidInput(format!(
            "Invalid thumbnails value:\n - {}",
            thumbnail_error_string(error)
        ))
    })
}

enum EncodedThumbnail {
    Base64 {
        width: u32,
        height: u32,
        tag: &'static str,
        compressed: Vec<u8>,
    },
    Raw(ThumbnailData, GCodeThumbnailFormat),
}

/// `Thumbnails.hpp:60-64`: render one callback result per configured definition.
pub(crate) fn append_rendered(
    output: &mut Vec<u8>,
    project: &Project,
    settings: &ProjectSettings,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let definitions = definitions(settings.printer.remaining.thumbnails.as_str())?;
    if definitions.is_empty() {
        return Ok(());
    }
    let Some(scene) = render::Scene::prepare(project, settings, cancel)? else {
        return Ok(());
    };
    let rendered = crate::parallel::par_range_map_try(definitions.len(), cancel, |position| {
        let definition = &definitions[position];
        let width = definition.width.round() as u32;
        let height = definition.height.round() as u32;
        let Some(image) = scene.image([width, height], cancel)? else {
            return Ok(None);
        };
        let encoded = match definition.format {
            GCodeThumbnailFormat::Png => EncodedThumbnail::Base64 {
                width: image.width(),
                height: image.height(),
                tag: "thumbnail",
                compressed: super::png::encode(&image),
            },
            GCodeThumbnailFormat::Jpg => EncodedThumbnail::Base64 {
                width: image.width(),
                height: image.height(),
                tag: "thumbnail_JPG",
                compressed: super::jpg::encode(&image),
            },
            GCodeThumbnailFormat::Qoi => EncodedThumbnail::Base64 {
                width: image.width(),
                height: image.height(),
                tag: "thumbnail_QOI",
                compressed: super::qoi::encode(&image),
            },
            format @ (GCodeThumbnailFormat::BttTft | GCodeThumbnailFormat::ColPic) => {
                EncodedThumbnail::Raw(image, format)
            }
        };
        Ok(Some(encoded))
    })?;
    let total = definitions.len();
    let mut first_colpic = true;
    for (position, item) in rendered.into_iter().enumerate() {
        let Some(item) = item else {
            continue;
        };
        match item {
            EncodedThumbnail::Base64 {
                width,
                height,
                tag,
                compressed,
            } => append_base64_dims(output, (width, height), tag, &compressed),
            EncodedThumbnail::Raw(image, format) => {
                append_image(
                    output,
                    &image,
                    format,
                    position + 1 == total,
                    &mut first_colpic,
                )?;
            }
        }
    }
    Ok(())
}

/// `Thumbnails.hpp::export_thumbnails_to_file`, supplied by caller-rendered frames.
pub(crate) fn append(
    output: &mut Vec<u8>,
    value: &str,
    images: &[ThumbnailData],
) -> Result<(), SliceError> {
    if images.is_empty() {
        return Ok(());
    }
    let definitions = definitions(value)?;
    let mut first_colpic = true;
    for (position, definition) in definitions.iter().enumerate() {
        for image in images.iter().filter(|image| {
            f64::from(image.width()) == definition.width.trunc()
                && f64::from(image.height()) == definition.height.trunc()
        }) {
            append_image(
                output,
                image,
                definition.format,
                position + 1 == definitions.len(),
                &mut first_colpic,
            )?;
        }
    }
    Ok(())
}

fn append_image(
    output: &mut Vec<u8>,
    image: &ThumbnailData,
    format: GCodeThumbnailFormat,
    last: bool,
    first_colpic: &mut bool,
) -> Result<(), SliceError> {
    match format {
        GCodeThumbnailFormat::BttTft => super::btt::append(image, output, last),
        GCodeThumbnailFormat::Qoi => {
            append_base64(output, image, "thumbnail_QOI", &super::qoi::encode(image))
        }
        GCodeThumbnailFormat::Png => {
            append_base64(output, image, "thumbnail", &super::png::encode(image))
        }
        GCodeThumbnailFormat::ColPic => {
            super::colpic::append(image, output, *first_colpic)?;
            *first_colpic = false;
        }
        GCodeThumbnailFormat::Jpg => {
            append_base64(output, image, "thumbnail_JPG", &super::jpg::encode(image))
        }
    }
    Ok(())
}

fn append_base64(output: &mut Vec<u8>, image: &ThumbnailData, tag: &str, compressed: &[u8]) {
    append_base64_dims(output, (image.width(), image.height()), tag, compressed);
}

fn append_base64_dims(
    output: &mut Vec<u8>,
    (width, height): (u32, u32),
    tag: &str,
    compressed: &[u8],
) {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = Vec::with_capacity(compressed.len().div_ceil(3) * 4);
    for chunk in compressed.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        encoded.push(ALPHABET[usize::from(first >> 2)]);
        encoded.push(ALPHABET[usize::from((first & 3) << 4 | second >> 4)]);
        encoded.push(if chunk.len() > 1 {
            ALPHABET[usize::from((second & 15) << 2 | third >> 6)]
        } else {
            b'='
        });
        encoded.push(if chunk.len() > 2 {
            ALPHABET[usize::from(third & 63)]
        } else {
            b'='
        });
    }
    output.extend_from_slice(b"; THUMBNAIL_BLOCK_START\n");
    let _ = std::io::Write::write_fmt(
        output,
        format_args!("\n;\n; {tag} begin {width}x{height} {}\n", encoded.len()),
    );
    for row in encoded.chunks(78) {
        output.extend_from_slice(b"; ");
        output.extend_from_slice(row);
        output.push(b'\n');
    }
    let _ = std::io::Write::write_fmt(
        output,
        format_args!("; {tag} end\n; THUMBNAIL_BLOCK_END\n\n"),
    );
}
