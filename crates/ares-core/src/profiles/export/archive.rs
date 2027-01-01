//! ZIP envelope for preset exports: deflate level 6, no directory entries,
//! caller-supplied local time, same `zip` crate as `project/export/members.rs`.

use std::io::{Cursor, Write};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::invalid;
use crate::SliceError;

pub(super) fn parse_local_time(local_time: &str) -> Result<zip::DateTime, SliceError> {
    if local_time.len() != 14 || !local_time.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid("local time must be YYYYMMDDHHMMSS"));
    }
    let field = |range: std::ops::Range<usize>| {
        local_time[range]
            .parse::<u16>()
            .map_err(|_| invalid("invalid local time"))
    };
    let year = field(0..4)?;
    let month = field(4..6)? as u8;
    let day = field(6..8)? as u8;
    let hour = field(8..10)? as u8;
    let minute = field(10..12)? as u8;
    let second = field(12..14)? as u8;
    zip::DateTime::from_date_and_time(year, month, day, hour, minute, second)
        .map_err(|error| invalid(format!("invalid local time: {error}")))
}

pub(super) fn write_archive(
    entries: Vec<(String, Vec<u8>)>,
    time: zip::DateTime,
) -> Result<Vec<u8>, SliceError> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(6))
            .last_modified_time(time);
        for (name, bytes) in entries {
            writer
                .start_file(name, options)
                .map_err(|error| invalid(error.to_string()))?;
            writer
                .write_all(&bytes)
                .map_err(|error| invalid(error.to_string()))?;
        }
        writer
            .finish()
            .map_err(|error| invalid(error.to_string()))?;
    }
    Ok(cursor.into_inner())
}
