# Damaged Project XML Uses Non-Namespace-Aware Raw Names

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2660-2669`: model XML is parsed with `XML_ParserCreate(nullptr)` (namespace-unaware Expat); handlers compare the raw element name via `strcmp` (`:3556-3605`, `:5126-5136`) and never check the root name or namespace URI.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:325-327,4078,4118-4134`: production attributes are looked up by literal names `p:path`, `p:UUID`, and `p:uuid`; a different declared prefix does not match, and `<x:object>` / `<x:Relationship>` are ignored because the raw name differs.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3650-3720`: config XML handlers likewise match raw unprefixed names except the literal `slic3rpe:shape` / `slic3rpe:text`.

## Rust Destination

- `crates/ares-core/src/project/xml.rs`, `xml/element.rs`, `xml/ignore.rs`, `xml/role.rs`: parse events with raw names removed from namespace resolution; remove namespace URI and root-element-name checks; ignore elements whose raw names are not in the role's literal vocabulary (root tag kept); keep well-formedness, depth, attribute, and character validity checks.
- `crates/ares-core/src/project/xml/attribute.rs`: keep literal production attribute mapping (`p:path` only; `xml:` namespace attributes preserved; other prefixed attributes dropped from serde fields).
- `crates/ares-core/src/project/model_xml.rs` / `load/graph.rs`: empty model documents with no recognized resources match Native's empty input error path.

## Included Behavior

- Missing or wrong `xmlns` on root model, relationships, and sub-relationships loads like Native.
- `q:` production prefix behaves as unparsed `p:` literal attributes; `x:`-prefixed core elements are ignored; an arbitrary root element name still parses its unprefixed children.

## Deferred Behavior

- Elements outside the literal handler vocabulary are ignored as a subtree, matching the common prefix-rewrite witness; exotic mixed prefixed/unprefixed wrapper trees are not deeply emulated.
