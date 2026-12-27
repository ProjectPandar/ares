# Shared Expat Normalizer for Relationships, Slice Info and Borrowed Inputs

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:1866-1878,5155-5165`: sub-model `.rels` are parsed through Expat; attributes use the same line-end and attribute-value normalization as the model/settings parts, and handlers keep entries read before a later syntax error.
- `OrcaSlicer.cpp:8126-8136` and the slice-info reader: `Metadata/slice_info.config` header attributes are read through Expat with the same attribute normalization; malformed sidecars stop at the first error and keep complete header entries.
- Expat-compatible XML text handling is a single rule set across every Expat-read part; relationship and slice-info readers must not carry a second quick_xml value decoder.

## Rust Destination

- `crates/ares-core/src/project/xml/expat.rs`: add a tolerant variant of the shared Expat normalizer that returns the valid normalized prefix on the first error; expose XML roles for relationships, model settings, slice info and model.
- `crates/ares-core/src/project/relationships.rs` (`parse_tolerant`): parse the normalized prefix through the one normalizer instead of quick_xml raw input.
- `crates/ares-core/src/project/slice_info.rs` (`SliceInfo::parse`): parse the normalized prefix through the one normalizer.
- `crates/ares-core/src/project/xml/attribute.rs`: remove the duplicated XML name comment line.
- `crates/ares-core/src/project/xml/encoding.rs` and `expat.rs` / `expat/normalizer.rs`: borrow decoded UTF-8/ASCII/ISO-8859-1 text when no conversion is needed, and keep the normalizer output borrowed until the first changed event; only then copy from that byte on.

## Included Behavior

- A sub-model `.rels` target with raw tab/CRLF line-ending whitespace or an entity expanding to a space resolves the same relation as Native; root `.rels` and slice-info attributes follow the same text rules.
- Normalization returns `Cow::Borrowed` when no byte changes; unchanged XML parts allocate no second copy and changed parts allocate only one output buffer from the first changed event.
- Duplicate comment line is gone; all existing damaged-project and parity rows remain unchanged.

## Deferred Behavior

- UTF-16 and non-ASCII ISO-8859-1 conversion still materialize owned UTF-8 text; only the common UTF-8/ASCII path borrows.
