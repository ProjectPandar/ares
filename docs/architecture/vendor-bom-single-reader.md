# Vendor JSON BOM handling and validation cost

## BOM boundary

Upstream vendor loading parses each JSON file with nlohmann's stream reader, whose
lexer consumes one UTF-8 BOM at the start of the stream. The CLI vendor loader must
not strip a BOM before calling the reader: stripping first lets the reader consume a
second BOM and accepts files Native rejects. `preset_sources/vendor.rs` therefore
passes the original bytes to `nlohmann_json::parse_stream` for the vendor manifest
and its model/preset subfiles; the reader alone handles the BOM. The same rule applies
to manifest/preset text consumers that need the BOM-free view for `sanitize`.

## Validation cost

The vendor loader validates the NLohmann-level structure before handing vendor bytes
to the core catalog loader. The benchmark command line loads the whole Bambu vendor
folder through `--load-settings` and `--load-filaments`; the release build must stay
within 2% of the 8b baseline. Repeated parsing work in the two readers is kept to the
parity validation needed for upstream diagnostics; no extra full-file parse may be
added on the load path.
