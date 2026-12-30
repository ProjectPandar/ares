use ares_core::{PlatePictureSet, PlatePictures, ThumbnailData};
use wasm_bindgen::JsCast;

const EDGE: u32 = 512;

#[derive(serde::Deserialize)]
struct Meta {
    plates: Vec<u32>,
}

/// Parses the `[meta_json, pixels]` JS array the worker sends.
pub(super) fn parse_js(pictures: Option<js_sys::Array>) -> Result<Option<PlatePictures>, String> {
    let Some(array) = pictures else {
        return Ok(None);
    };
    if array.length() != 2 {
        return Err("plate pictures need a two-element array".into());
    }
    let meta = array.get(0).as_string();
    let pixels = array
        .get(1)
        .dyn_into::<js_sys::Uint8Array>()
        .ok()
        .map(|bytes| bytes.to_vec());
    parse(meta.as_deref(), pixels)
}

/// Parses the page's raw bottom-up RGBA views: one 512×512 image per view in
/// `primary`, `no_light`, `top`, `pick` order for each plate.
pub(super) fn parse(
    meta_json: Option<&str>,
    pixels: Option<Vec<u8>>,
) -> Result<Option<PlatePictures>, String> {
    let (meta_json, pixels) = match (meta_json, pixels) {
        (None, None) => return Ok(None),
        (Some(meta), Some(pixels)) if !meta.trim().is_empty() => (meta, pixels),
        (Some(meta), Some(_)) if meta.trim().is_empty() => return Ok(None),
        _ => return Err("plate pictures require both metadata and pixels".into()),
    };
    let meta: Meta = serde_json::from_str(meta_json)
        .map_err(|error| format!("invalid picture metadata: {error}"))?;
    let image_bytes = (EDGE as usize)
        .checked_mul(EDGE as usize)
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| "plate picture size overflow".to_owned())?;
    let expected = meta
        .plates
        .len()
        .checked_mul(image_bytes * 4)
        .ok_or_else(|| "plate pictures size overflow".to_owned())?;
    if pixels.len() != expected {
        return Err(format!(
            "plate pictures need {expected} RGBA bytes for {} plates, got {}",
            meta.plates.len(),
            pixels.len()
        ));
    }
    let mut offset = 0usize;
    let image = |pixels: &[u8], offset: &mut usize| -> Result<ThumbnailData, String> {
        let start = *offset;
        *offset += image_bytes;
        ThumbnailData::new(EDGE, EDGE, pixels[start..start + image_bytes].to_vec())
            .map_err(|error| error.to_string())
    };
    let mut plates = Vec::with_capacity(meta.plates.len());
    for plate in meta.plates {
        let primary = image(&pixels, &mut offset)?;
        let no_light = image(&pixels, &mut offset)?;
        let top = image(&pixels, &mut offset)?;
        let pick = image(&pixels, &mut offset)?;
        plates.push(PlatePictureSet {
            plate,
            primary,
            no_light,
            top,
            pick,
        });
    }
    Ok(Some(PlatePictures { plates }))
}
