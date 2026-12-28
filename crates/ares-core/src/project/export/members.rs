use std::io::{Seek, Write};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::invalid;
use crate::SliceError;

pub(super) fn write_members<W: Write + Seek>(
    mut writer: ZipWriter<W>,
    entries: Vec<(String, Vec<u8>)>,
    auxiliary: &[(String, Vec<u8>)],
    auxiliary_at: usize,
) -> Result<W, SliceError> {
    // Native miniz supplies local wall time when absent; the ZIP epoch keeps
    // the envelope repeatable without changing a member payload.
    let options = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    let mut write = |name: &str, bytes: &[u8]| -> Result<(), SliceError> {
        // bbs_3mf.cpp:6912–6919, 6959–7024: PNGs are stored, including
        // generated plate previews. File-backed WebP pictures use Deflate.
        let method = if name.ends_with(".png") {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        writer
            .start_file(name, options.compression_method(method))
            .map_err(|err| invalid(err.to_string()))?;
        writer
            .write_all(bytes)
            .map_err(|err| invalid(err.to_string()))
    };
    for (index, (name, bytes)) in entries.iter().enumerate() {
        if index == auxiliary_at {
            for (name, bytes) in auxiliary {
                write(name, bytes)?;
            }
        }
        write(name, bytes)?;
    }
    if auxiliary_at >= entries.len() {
        for (name, bytes) in auxiliary {
            write(name, bytes)?;
        }
    }
    drop(write);
    writer.finish().map_err(|err| invalid(err.to_string()))
}
