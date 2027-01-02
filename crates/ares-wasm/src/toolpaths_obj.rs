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
        let result = self
            .write_toolpaths_obj(filename, |bytes| {
                let array = js_sys::Uint8Array::from(bytes);
                on_chunk
                    .call1(&JsValue::NULL, array.as_ref())
                    .map_err(|error| callback_error(&error))?;
                Ok(())
            })
            .map_err(|error| JsError::new(&error))?;
        let object = js_sys::Object::new();
        let names = js_sys::Array::new();
        let size = match result {
            None => 0,
            Some((obj_name, mtl_name, size)) => {
                names.push(&JsValue::from_str(&obj_name));
                names.push(&JsValue::from_str(&mtl_name));
                size
            }
        };
        set(&object, "names", &names)?;
        set(&object, "size", &JsValue::from_f64(size as f64))?;
        Ok(object.into())
    }

    /// The same ZIP as `exportToolpathsObj`, returned as bytes for native callers.
    pub fn export_toolpaths_obj_bytes(&mut self, filename: &str) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let result = self.write_toolpaths_obj(filename, |chunk| {
            bytes.extend_from_slice(chunk);
            Ok(())
        })?;
        Ok(if result.is_some() { bytes } else { Vec::new() })
    }

    /// `GCodeViewer::can_export_toolpaths` (`GCodeViewer.cpp:2589-2598`) over the current
    /// viewer visible range.
    #[wasm_bindgen(js_name = canExportToolpaths)]
    pub fn can_export_toolpaths(&self) -> bool {
        self.viewer.can_export_toolpaths()
    }
}

impl VertexBuffers {
    fn write_toolpaths_obj(
        &mut self,
        filename: &str,
        on_chunk: impl FnMut(&[u8]) -> Result<(), String>,
    ) -> Result<Option<(String, String, u64)>, String> {
        let (obj_name, mtl_name) = split_names(filename);
        if !self.viewer.can_export_toolpaths() {
            return Ok(None);
        }
        let mut mtl = Vec::new();
        let mut zip = ZipWriter::new_stream(ChunkWriter::new(on_chunk));
        let options = SimpleFileOptions::default()
            .last_modified_time(zip::DateTime::default())
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(1));
        zip.start_file(&obj_name, options.large_file(true))
            .map_err(|error| error.to_string())?;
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
        .map_err(|error| error.to_string())?;
        zip.start_file(&mtl_name, options)
            .map_err(|error| error.to_string())?;
        zip.write_all(&mtl).map_err(|error| error.to_string())?;
        let size = zip
            .finish()
            .map_err(|error| error.to_string())?
            .into_inner()
            .finish()
            .map_err(|error| error.to_string())?;
        Ok(Some((obj_name, mtl_name, size)))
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

struct ChunkWriter<F: FnMut(&[u8]) -> Result<(), String>> {
    on_chunk: F,
    buffer: Vec<u8>,
    total: u64,
}

impl<F: FnMut(&[u8]) -> Result<(), String>> ChunkWriter<F> {
    fn new(on_chunk: F) -> Self {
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
        (self.on_chunk)(&self.buffer).map_err(io::Error::other)?;
        self.total += self.buffer.len() as u64;
        self.buffer.clear();
        Ok(())
    }

    fn finish(mut self) -> io::Result<u64> {
        self.flush_chunk()?;
        Ok(self.total)
    }
}

impl<F: FnMut(&[u8]) -> Result<(), String>> Write for ChunkWriter<F> {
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
