//! `File > Export toolpaths as OBJ` browser binding: a deflate ZIP streamed in chunks.

use std::io::{self, Write};

use wasm_bindgen::prelude::*;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::VertexBuffers;

const ZIP_CHUNK_SIZE: usize = 1024 * 1024;

/// `GCodeViewer::export_toolpaths_to_obj` (`GCodeViewer.cpp:3096-3110`) with
/// the browser's single download: a deflate ZIP with fixed timestamps, data
/// descriptors and compressed chunks delivered to `onChunk` (~1 MiB each).
/// Returns `{names, size}`; `names` is empty when the visible range has no extrusion.
#[wasm_bindgen]
impl VertexBuffers {
    #[wasm_bindgen(js_name = exportToolpathsObj)]
    pub fn export_toolpaths_obj(
        &mut self,
        filename: &str,
        on_chunk: &js_sys::Function,
    ) -> Result<JsValue, JsError> {
        let (obj_name, mtl_name) = split_names(filename);
        if !self.viewer.can_export_toolpaths() {
            let object = js_sys::Object::new();
            set(&object, "names", &js_sys::Array::new())?;
            set(&object, "size", &JsValue::from_f64(0.0))?;
            return Ok(object.into());
        }
        let mut mtl = Vec::new();
        let mut zip = ZipWriter::new_stream(ChunkWriter::new(on_chunk));
        let options = SimpleFileOptions::default()
            .last_modified_time(zip::DateTime::default())
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(1));
        zip.start_file(&obj_name, options.large_file(true))
            .map_err(js_error)?;
        ares_vgcode::export_toolpaths_obj(
            &mut self.viewer,
            filename,
            ares_core::ORCA_SLICER_COMPATIBILITY_VERSION,
            |chunk| zip.write_all(chunk),
            |chunk| {
                mtl.extend_from_slice(chunk);
                Ok::<(), io::Error>(())
            },
        )
        .map_err(js_error)?;
        zip.start_file(&mtl_name, options).map_err(js_error)?;
        zip.write_all(&mtl).map_err(js_error)?;
        let size = zip
            .finish()
            .map_err(js_error)?
            .into_inner()
            .finish()
            .map_err(js_error)?;
        let object = js_sys::Object::new();
        let names = js_sys::Array::new();
        names.push(&JsValue::from_str(&obj_name));
        names.push(&JsValue::from_str(&mtl_name));
        set(&object, "names", &names)?;
        set(&object, "size", &JsValue::from_f64(size as f64))?;
        Ok(object.into())
    }

    /// `GCodeViewer::can_export_toolpaths` (`GCodeViewer.cpp:2589-2598`) over the current
    /// viewer visible range.
    #[wasm_bindgen(js_name = canExportToolpaths)]
    pub fn can_export_toolpaths(&self) -> bool {
        self.viewer.can_export_toolpaths()
    }
}

fn split_names(filename: &str) -> (String, String) {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let stem = base.rsplit_once('.').map_or(base, |(stem, _)| stem);
    (format!("{stem}.obj"), format!("{stem}.mtl"))
}

fn set(object: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsError> {
    js_sys::Reflect::set(object, &JsValue::from_str(key), value)
        .map(|_| ())
        .map_err(|_| JsError::new("failed to build the export result object"))
}

fn js_error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

struct ChunkWriter<'a> {
    on_chunk: &'a js_sys::Function,
    buffer: Vec<u8>,
    total: u64,
}

impl<'a> ChunkWriter<'a> {
    fn new(on_chunk: &'a js_sys::Function) -> Self {
        Self {
            on_chunk,
            buffer: Vec::with_capacity(ZIP_CHUNK_SIZE + 4096),
            total: 0,
        }
    }

    fn flush_chunk(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let array = js_sys::Uint8Array::from(self.buffer.as_slice());
        self.on_chunk
            .call1(&JsValue::NULL, array.as_ref())
            .map_err(|error| io::Error::other(callback_error(&error)))?;
        self.total += self.buffer.len() as u64;
        self.buffer.clear();
        Ok(())
    }

    fn finish(mut self) -> io::Result<u64> {
        self.flush_chunk()?;
        Ok(self.total)
    }
}

impl Write for ChunkWriter<'_> {
    fn write(&mut self, mut data: &[u8]) -> io::Result<usize> {
        let len = data.len();
        while !data.is_empty() {
            let space = ZIP_CHUNK_SIZE - self.buffer.len();
            let take = space.min(data.len());
            self.buffer.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.buffer.len() >= ZIP_CHUNK_SIZE {
                self.flush_chunk()?;
            }
        }
        Ok(len)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_chunk()
    }
}

fn callback_error(error: &JsValue) -> String {
    error
        .as_string()
        .or_else(|| {
            js_sys::Reflect::get(error, &JsValue::from_str("message"))
                .ok()
                .and_then(|message| message.as_string())
        })
        .unwrap_or_else(|| "toolpath export callback failed".to_owned())
}
