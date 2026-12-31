//! PNG decode matching `libslic3r/PNGReadWrite.cpp` on libpng 1.6.59: PNG only, 8-bit gray for
//! `decode_png`, RGB/RGBA (8/16-bit, no strip/narrow) for `decode_colored_png`, and libpng's
//! row-by-row interlace output when Adam7 is not expanded.

use super::{ImageColorscale, ImageGreyscale};
use miniz_oxide::inflate::decompress_to_vec_zlib;

const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

#[derive(Clone, Copy)]
struct Header {
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    interlace: u8,
}

fn parse_chunk(bytes: &[u8], pos: usize) -> Option<(&[u8; 4], &[u8], usize)> {
    if bytes.len().saturating_sub(pos) < 12 {
        return None;
    }
    let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().ok()?) as usize;
    let end = pos.checked_add(12)?.checked_add(len)?;
    if end > bytes.len() {
        return None;
    }
    let kind: &[u8; 4] = bytes[pos + 4..pos + 8].try_into().ok()?;
    let data = &bytes[pos + 8..pos + 8 + len];
    let expected = u32::from_be_bytes(bytes[pos + 8 + len..end].try_into().ok()?);
    let mut crc_input = Vec::with_capacity(4 + len);
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    if crc32fast::hash(&crc_input) != expected {
        return None;
    }
    Some((kind, data, end))
}

fn parse_header(data: &[u8]) -> Option<Header> {
    if data.len() != 13 {
        return None;
    }
    let width = u32::from_be_bytes(data[0..4].try_into().ok()?);
    let height = u32::from_be_bytes(data[4..8].try_into().ok()?);
    let bit_depth = data[8];
    let color_type = data[9];
    let compression = data[10];
    let filter = data[11];
    let interlace = data[12];
    if width == 0 || height == 0 || compression != 0 || filter != 0 || interlace > 1 {
        return None;
    }
    let valid_depth = match color_type {
        0 => matches!(bit_depth, 1 | 2 | 4 | 8 | 16),
        2 | 4 | 6 => matches!(bit_depth, 8 | 16),
        3 => matches!(bit_depth, 1 | 2 | 4 | 8),
        _ => false,
    };
    if !valid_depth {
        return None;
    }
    Some(Header {
        width,
        height,
        bit_depth,
        color_type,
        interlace,
    })
}

fn read_info(bytes: &[u8]) -> Option<(Header, usize)> {
    if bytes.len() < 8 || bytes[..8] != SIGNATURE {
        return None;
    }
    let (kind, data, next) = parse_chunk(bytes, 8)?;
    if kind != b"IHDR" {
        return None;
    }
    let header = parse_header(data)?;
    let mut pos = next;
    loop {
        if bytes.len().saturating_sub(pos) < 8 {
            return None;
        }
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().ok()?) as usize;
        let kind: &[u8; 4] = bytes[pos + 4..pos + 8].try_into().ok()?;
        if kind == b"IDAT" {
            return Some((header, pos));
        }
        if bytes.len().saturating_sub(pos) < 12 + len {
            return None;
        }
        let (_, _, next) = parse_chunk(bytes, pos)?;
        pos = next;
    }
}

pub(super) fn is_png(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == SIGNATURE
}

pub(super) fn is_decodable_8bit_png(bytes: &[u8]) -> bool {
    let Some((header, _)) = read_info(bytes) else {
        return false;
    };
    header.bit_depth == 8 && matches!(header.color_type, 0 | 2 | 6)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a = i32::from(a);
    let b = i32::from(b);
    let c = i32::from(c);
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn unfilter(filter: u8, row: &mut [u8], prev: &[u8], bpp: usize) -> bool {
    match filter {
        0 => {}
        1 => {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
        }
        2 => {
            for i in 0..row.len() {
                row[i] = row[i].wrapping_add(prev[i]);
            }
        }
        3 => {
            for i in 0..row.len() {
                let a = if i >= bpp { u16::from(row[i - bpp]) } else { 0 };
                let avg = ((a + u16::from(prev[i])) / 2) as u8;
                row[i] = row[i].wrapping_add(avg);
            }
        }
        4 => {
            for i in 0..row.len() {
                let a = if i >= bpp { row[i - bpp] } else { 0 };
                let c = if i >= bpp { prev[i - bpp] } else { 0 };
                row[i] = row[i].wrapping_add(paeth(a, prev[i], c));
            }
        }
        _ => return false,
    }
    true
}

fn read_filtered_row(
    raw: &[u8],
    pos: &mut usize,
    rowbytes: usize,
    prev: &mut Vec<u8>,
    bpp: usize,
) -> Option<Vec<u8>> {
    if *pos + 1 + rowbytes > raw.len() {
        return None;
    }
    let filter = raw[*pos];
    *pos += 1;
    let mut row = raw[*pos..*pos + rowbytes].to_vec();
    *pos += rowbytes;
    if !unfilter(filter, &mut row, prev, bpp) {
        return None;
    }
    *prev = row.clone();
    Some(row)
}

fn decode_image(bytes: &[u8], header: Header, bottom_up: bool, read_end: bool) -> Option<Vec<u8>> {
    let channels: usize = match header.color_type {
        0 => 1,
        2 => 3,
        6 => 4,
        _ => return None,
    };
    let sample_bytes = if header.bit_depth == 16 { 2 } else { 1 };
    let bpp = channels * sample_bytes;
    let width = header.width as usize;
    let height = header.height as usize;
    let rowbytes = width.checked_mul(bpp)?;
    let mut pos = read_info(bytes)?.1;
    let mut idat = Vec::new();
    let mut saw_idat = false;
    loop {
        let remaining = bytes.len().saturating_sub(pos);
        if remaining < 8 {
            if read_end {
                return None;
            }
            break;
        }
        let kind: &[u8; 4] = bytes[pos + 4..pos + 8].try_into().ok()?;
        if kind == b"IDAT" {
            let (_, data, next) = parse_chunk(bytes, pos)?;
            idat.extend_from_slice(data);
            saw_idat = true;
            pos = next;
            continue;
        }
        if !saw_idat {
            return None;
        }
        if kind == b"IEND" {
            if read_end {
                let (_, _, _) = parse_chunk(bytes, pos)?;
            }
            break;
        }
        if read_end {
            let (_, _, next) = parse_chunk(bytes, pos)?;
            pos = next;
        } else {
            break;
        }
    }
    if !saw_idat {
        return None;
    }
    let raw = decompress_to_vec_zlib(&idat).ok()?;
    let mut output = vec![0u8; height.checked_mul(rowbytes)?];
    if header.interlace == 0 {
        if raw.len() < height * (1 + rowbytes) {
            return None;
        }
        let mut pos = 0usize;
        let mut prev = vec![0u8; rowbytes];
        for y in 0..height {
            let filter = raw[pos];
            pos += 1;
            let mut row = raw[pos..pos + rowbytes].to_vec();
            pos += rowbytes;
            if !unfilter(filter, &mut row, &prev, bpp) {
                return None;
            }
            let dest = if bottom_up { height - 1 - y } else { y };
            output[dest * rowbytes..(dest + 1) * rowbytes].copy_from_slice(&row);
            prev = row;
        }
    } else {
        const PASSES: [(usize, usize, usize, usize); 7] = [
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ];
        let mut pos = 0usize;
        let mut pass_rows: Vec<Vec<u8>> = Vec::new();
        for (x0, y0, dx, dy) in PASSES {
            let pass_width = if width > x0 {
                (width - x0).div_ceil(dx)
            } else {
                0
            };
            let pass_height = if height > y0 {
                (height - y0).div_ceil(dy)
            } else {
                0
            };
            if pass_width == 0 || pass_height == 0 {
                continue;
            }
            let prowbytes = pass_width * bpp;
            let mut prev = vec![0u8; prowbytes];
            for _ in 0..pass_height {
                pass_rows.push(read_filtered_row(
                    &raw, &mut pos, prowbytes, &mut prev, bpp,
                )?);
            }
        }
        for i in 0..height {
            let pass_row = pass_rows.get(i)?;
            let dest = if bottom_up { height - 1 - i } else { i };
            let start = dest * rowbytes;
            output[start..start + pass_row.len()].copy_from_slice(pass_row);
        }
    }
    Some(output)
}

pub(super) fn decode_png(bytes: &[u8]) -> Option<ImageGreyscale> {
    let (header, _) = read_info(bytes)?;
    if header.color_type != 0 || header.bit_depth != 8 {
        return None;
    }
    let buf = decode_image(bytes, header, false, false)?;
    Some(ImageGreyscale {
        cols: header.width as usize,
        rows: header.height as usize,
        buf,
    })
}

pub(super) fn decode_colored_png(bytes: &[u8]) -> Option<ImageColorscale> {
    let (header, _) = read_info(bytes)?;
    let bytes_per_pixel = match header.color_type {
        2 => 3,
        6 => 4,
        _ => return None,
    };
    let buf = decode_image(bytes, header, true, true)?;
    Some(ImageColorscale {
        cols: header.width as usize,
        rows: header.height as usize,
        bytes_per_pixel,
        buf,
    })
}
