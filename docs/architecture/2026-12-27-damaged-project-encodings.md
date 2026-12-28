# Damaged Project Input Encodings and BOMs

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2660-2669,3560-3585`: model XML is parsed by Expat through `XML_ParserCreate(nullptr)`; Expat accepts a UTF-8 BOM and XML declaration encodings UTF-8, UTF-16, ISO-8859-1, and US-ASCII, plus UTF-16 BOMs.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2791-2810,3500-3556`: project settings and filament sequence JSON are parsed through nlohmann `json::parse`; a leading UTF-8 BOM is accepted, while malformed/unsupported bytes follow the existing non-fatal settings/filament handling.
- Other XML sidecars use the same Expat parser (`_extract_xml_from_archive`, `:2594-2650`).

## Rust Destination

- `crates/ares-core/src/project/xml.rs`: centralize XML decoding before validation/deserialization: strip UTF-8 BOM, decode UTF-16LE/BE with BOM (or XML declaration `UTF-16` with BOM), transcode ISO-8859-1 and US-ASCII from the XML declaration to UTF-8; reject unsupported declarations with the existing invalid-XML shape.
- `crates/ares-core/src/project/load/settings.rs` / `load/archive/cli_config.rs` / `raw_settings/deserialize.rs`: strip UTF-8 BOM in every project JSON reader (shared helper); keep nlohmann's UTF-8-only JSON rule.
- Direct quick-xml readers (`export/saved.rs`, `plate_custom_gcodes.rs`, `export/saved_inspection.rs`) use the same XML decoding helper.

## Included Behavior

- Saved project XML members encoded as UTF-8 with BOM, UTF-16LE/BE with BOM, ISO-8859-1, or US-ASCII (declared in XML) load and export like Native.
- UTF-8 BOM in `Metadata/project_settings.config`, `Metadata/filament_sequence.json`, `Metadata/model_settings.config`, and `3D/3dmodel.model` loads like Native.
- A non-ASCII ISO-8859-1 object name round-trips as UTF-8 in native export output.

## Deferred Behavior

- JSON members encoded as UTF-16 are not transcoded; nlohmann rejects them like other malformed bytes.
- Encodings beyond UTF-8/UTF-16/ISO-8859-1/US-ASCII are not decoded.
