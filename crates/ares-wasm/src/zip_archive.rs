//! `FileArchiveDialog` archive listing and chosen-entry reads.
use ares_core::ZipArchiveReader;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct ZipArchiveHandle {
    reader: ZipArchiveReader,
}

#[wasm_bindgen(js_name = openZipArchive)]
pub fn open_zip_archive_wasm(input: Vec<u8>) -> Result<ZipArchiveHandle, JsValue> {
    let reader = ZipArchiveReader::open(input).map_err(crate::plater::js_error)?;
    Ok(ZipArchiveHandle { reader })
}

#[wasm_bindgen]
impl ZipArchiveHandle {
    pub fn entries(&self) -> String {
        serde_json::to_string(self.reader.entries()).expect("ZIP archive entries serialize")
    }

    pub fn read(&mut self, index: usize) -> Result<Vec<u8>, JsValue> {
        self.reader.read(index).map_err(crate::plater::js_error)
    }
}
