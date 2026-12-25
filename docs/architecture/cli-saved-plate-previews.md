# Preview ownership in saved CLI exports

## Source behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) stores
preview paths on each plate. `libslic3r/Format/bbs_3mf.cpp:4714–4729`
reads the primary, no-light, top and pick file names. The importer
extracts PNGs and attaches the paths to the owning `PlateData` by ID
at `:2124–2127,2452–2458`. A plate can reference an image whose file
number differs from the plate ID.

`OrcaSlicer.cpp:7407–7504` checks the participating plates for missing
images. When any group needs rendering and no GL context is available,
`:7524–7531,7573–7578` disables thumbnail generation. The exporter
copies the available files under the owner's number without adding a
small companion (`bbs_3mf.cpp:6579–6634`). When the selected plate
has the complete set, `OrcaSlicer.cpp:7877–7916` decodes the primary.
`bbs_3mf.cpp:6530–6545,6959–7013` then encodes both sizes.

`OrcaSlicer.cpp:8081–8082,8389–8405` passes the zero-based selection.
`bbs_3mf.cpp:6486–6491,6888,7072–7117` writes cover relationships for
images it stored on the selected plate, or plate one for the whole
project. `:8542–8564` writes the paths into each plate's metadata.
The plate also retains its own maps, loaded at `:4683–4708` and written
at `:8512–8535` after `slic3r/GUI/PartPlate.cpp:8548–8553,8422–8441`
applies and stores its config.

## Rust boundary

In `ares-core/src/project/export`, resolve the complete referenced PNG
set in `saved_assets` and associate it with its `plater_id`. Carry the
owner through `sliced/selection.rs`, `project/export.rs` and the XML
writers. Replace the first-plate shortcuts for preview references and
unsliced maps. Use the existing map parser in `saved_presets/plates.rs`.
Keep the headless CLI and the existing primary encoder. Several plates
can have images; [the rules for several plates](saved-many-plates-sliced-export.md)
say which ones stay. Partial groups, rendering, sliced map selection and
refusal codes are separate.

## Verification

Resave `tests/parity/validation/print-bed-two-plates.3mf` with Native.
Export the same resave through both CLIs. Compare the unsliced archive,
including the four copied images, plate two's map and the root
relationships. With `--slice 2`, compare the five preview members in
order, `Metadata/model_settings.config` and `_rels/.rels`, including
the selected cover. Compare the stable fields in both CLI reports.
