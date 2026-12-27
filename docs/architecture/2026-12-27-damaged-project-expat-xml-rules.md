# Damaged Project Expat XML Rules

## Upstream Boundary

- Expat `initScan`/`processXmlDecl`: only `ISO-8859-1`, `US-ASCII`, `UTF-8`, `UTF-16`, `UTF-16BE`, `UTF-16LE` (case-insensitive) are known; detected UTF-16 width must fit the declared encoding; UTF-16 without BOM is recognized from `3C 00`/`00 3C`; the declaration is read from bytes before `?>`; declaration must be at offset 0 after the BOM, with `version`, optional `encoding`, optional `standalone` (`yes`/`no`), version value unchecked.
- Expat prolog/epilog: only whitespace, comments and PIs after the root; comments containing `--`, `<` in declaration or attribute values, duplicate attributes, invalid attribute names and invalid character/undefined entity references are refused; DOCTYPE accepted with internal general entities expanded in text and attributes; nothing external loaded; amplification bounded.
- `bbs_3mf.cpp:689-708`: unknown model `unit` values default to millimetres.
- `bbs_3mf.cpp:3556-3605,5126-5136`: handlers compare raw names with no parent tracking, so known elements inside unknown elements are still read; unknown tags are dropped while content remains. Expat has no 1024-attribute or 256-depth cap.
- `bbs_3mf.cpp:1866-1878`: sub-model relationship extraction ignores the parse result, keeping entries read before damage; root `.rels` stays required.

## Rust Destination

- `crates/ares-core/src/project/xml/encoding.rs`: Expat encoding/declaration decoder.
- `crates/ares-core/src/project/xml/expat.rs` + `expat/entities.rs`: validating/normalizing pass (DOCTYPE entity expansion, raw-name known-element retention, unlimited attributes/depth, prolog/epilog checks) feeding the existing serde structures.
- `project/relationships.rs::parse_tolerant` for damaged sub-model rels; `project/load/graph.rs` keeps entries read before a syntax error.
- `project/model_xml.rs` (`ModelUnit`): known unit names map to their factors and unknown values default to millimetres.
- `project/xml.rs`: uses the Expat pass for model, object model, model settings, slice info and both `.rels` roles.

## Included Behavior

- R2-R12 rules above match Native on accept/refuse and outputs; R10 missing vertex/object and R11 damaged sub-rels keep their 250/generic model-load behavior.

## Deferred Behavior

- Expat 1.1 character-table edge cases outside the XML 1.0 set; external entity fetching is intentionally not performed.
