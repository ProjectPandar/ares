# SPEC: 3MF import ignores required-extension declarations

Status: **proposed.** 3MF import compatibility chain 2.

## Upstream boundary

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:

- `src/libslic3r/Format/bbs_3mf.cpp:3729-3736`
  `_BBS_3MF_Importer::_handle_start_model` reads only the `unit`
  attribute through `bbs_get_unit_factor`; it never reads
  `requiredextensions`.
- `src/libslic3r/Format/3mf.cpp:1606-1612` `_3MF_Importer::_handle_start_model`
  likewise reads only `unit`.
- The only `requiredextensions` handling is the writer at
  `bbs_3mf.cpp:7198`, which always emits the production-extension
  declaration.

Ares currently records root `requiredextensions` and `xmlns:*` in
`crates/ares-core/src/project/xml.rs::validate_attributes` and calls
`crates/ares-core/src/project/xml/model.rs::validate_required_extensions`,
which refuses unbound prefixes, non-production/material namespaces, and
duplicated required namespaces with
`invalid project model XML: unsupported required extension`.

## Proposed exact behavior

On model XML deserialization, `requiredextensions` is a record-only
attribute. It must not reject the document for unknown, unbound,
non-production/material, or repeated extension tokens. XML
well-formedness, literal characters, entity rules, attribute limits, and
all other model XML checks remain unchanged. `ModelDocument` keeps
decoding the attribute as a string for wire fidelity, and the plain
`--export-3mf` admission behavior is unchanged.

Destination: `crates/ares-core/src/project/xml.rs` and
`crates/ares-core/src/project/xml/model.rs`.

## Included / deferred

Included: root `requiredextensions` containing unknown declared prefix,
unknown undeclared prefix, unknown-only prefixes, production, and
material extensions. No extension-specific payload semantics are added.

Deferred: any future interpretation of extension namespaces or payloads;
exporter declaration changes. Unknown elements remain covered by chain 1.

## Verification

Committed fixture pair derived from the approved slicing control
`tests/parity/3mf-resource-vertex-defaults/control.3mf`, changing only
the root model attributes to add `xmlns:m`, `xmlns:x`, and
`requiredextensions` tokens; no geometry or metadata changes. A public
Native-backed parity test runs fresh Native `--slice 0 --outputdir` on
control, positive, unknown-only positive, and a repeat, then validated
Ares API and bare CLI with strict complete generator-only byte equality
and raw API/CLI equality in both official and seeded lanes. RED is the
target required-extension refusal; GREEN must preserve every complete
stream.
