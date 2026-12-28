# Model Document Structure Rules for Duplicate Sections and Nested Metadata

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3556-3605,3650-3720`: Expat start/end handlers accumulate `<resources>` objects and `<build>` items across repeated elements; a second `<resources>` or `<build>` (including empty ones) is accepted and both sets count.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4118-4133,4361-4385`: `_handle_start_item` resolves `objectid` against `m_current_objects` at the point the item is parsed; a `<build>` before the matching `<resources>` fails with `can not find object id <id> to builditem`/model load error. The same rule applies to nested `<metadatagroup><metadata name="Title">inside</metadata></metadatagroup>` inside `<object>` or `<item>`: `_handle_end_metadata` records it in `model_info.metadata_items`, overwriting the document-level Title.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4142-4160`: metadata elements are global model metadata regardless of the structural group carrying them.

## Rust Destination

- `crates/ares-core/src/project/model_xml/document.rs`: merge repeated `<resources>` (`color_groups`/`objects` appended) and `<build>` items instead of returning duplicate-field errors; collect metadata from nested `metadatagroup` children of objects and items into the document metadata list in document order.
- `crates/ares-core/src/project/model_xml.rs`: deserialize `metadatagroup` metadata into object/item metadata stores (and preserve the sentinel text decoding).
- `crates/ares-core/src/project/xml/element.rs`, `expat/normalizer.rs`: keep `metadatagroup` in the Model role and record closed object ids so a Model `<item>` without a path checked before its resources fail at load.
- `crates/ares-core/src/project/load/graph.rs`: exposes the merged objects/build items unchanged.

## Included Behavior

- Repeated empty `<resources/>`/`<build/>` and a second build carrying the original item load like Native (`--info` 0; two items colliding at `--slice 1` exit 155 `-101`); a second resources object with its own build item is counted.
- `<build>` placed before `<resources>` exits 250 with Native's model-load stderr; an empty build before resources remains accepted.
- `<metadatagroup><metadata name="Title">inside</metadata></metadatagroup>` inside an object or item exports Title `inside`, matching Native archive contents.

## Deferred Behavior

- Other document-order rules already covered by the Expat pass remain unchanged.
