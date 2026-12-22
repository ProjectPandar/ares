# SPEC: 3MF import ignores unknown model elements

Status: **proposed.** 3MF import compatibility chain 1.

## Upstream boundary

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`
(`src/libslic3r/Format/bbs_3mf.cpp` and `src/libslic3r/Format/3mf.cpp`):

- Start-tag dispatch `_BBS_3MF_Importer::_handle_start_model_xml_element`
  (`bbs_3mf.cpp:3556-3600`) and end-tag dispatch
  `_handle_end_model_xml_element` (`:3602-3645`) compare literal tag names
  with `strcmp` against the fixed list in `:256-271`
  (`model`, `resources`, `m:colorgroup`, `m:color`, `object`, `mesh`,
  `vertices`, `vertex`, `triangles`, `triangle`, `components`, `component`,
  `build`, `item`, `metadata`). Any other tag name matches no branch and
  returns success without changing importer state.
- The legacy `_3MF_Importer` has the same literal dispatch for its
  vocabulary in `3mf.cpp:1483-1560`.
- Expat's callbacks are flat: unknown tags are ignored wherever they appear.
  Namespace prefixes are not resolved; `m:colorgroup` and `m:color` are
  recognized by literal tag name only.

Ares currently rejects every model start/empty element outside the fixed
core/material namespace+local-name set in
`crates/ares-core/src/project/xml/element.rs` (`validate_model`), reached
from `crates/ares-core/src/project/xml.rs` (`validate_xml`). This refuses
valid production 3MFs carrying extension payloads such as
`basematerials`, material textures, vendor elements, production elements,
or a core-namespace `colorgroup`.

## Proposed exact behavior

For `XmlRole::Model`, when validating a model document:

- Keep the root `model` validation unchanged (core namespace `model`).
- Classify non-root start/empty elements using the existing recognized
  vocabulary: core namespace with `model`, `metadata`, `resources`,
  `object`, `mesh`, `vertices`, `vertex`, `triangles`, `triangle`,
  `components`, `component`, `build`, `item`; material namespace with
  `colorgroup`, `color`.
- Elements outside that vocabulary are ignored in the deserialization view,
  including their subtree, mirroring upstream's lack of importer state for
  unknown tags. Recognized elements continue to be deserialized exactly as
  before.
- XML well-formedness, literal-character, entity, depth, attribute-count,
  and attribute-name checks still run across the whole document, including
  ignored subtrees. Non-model XML roles keep their existing namespace
  validation.
- No diagnostic I/O, filename heuristics, public API, or relaxed limits.

Destination: `crates/ares-core/src/project/xml.rs` and
`crates/ares-core/src/project/xml/element.rs`.

## Included / deferred

Included: ignoring unknown model start/empty elements and their subtrees
while retaining XML security/well-formedness checks, covering
`<basematerials>`, `<m:texture2dgroup>`/`<m:textexcoord>`,
`<m:texture2d>`, vendor elements, production elements, and a
core-namespace `<colorgroup>`/`<color>`; recognized core elements and
`m:colorgroup`/`m:color` remain parsed.

Deferred: literal-prefix element aliasing (`<c:object>` bound to the core
namespace is currently accepted by namespace/local-name matching although
upstream literal `strcmp` would ignore it); known elements nested inside
an ignored unknown element (the whole unknown subtree is ignored here);
metadata elements inside resources or unknown wrappers. These remain
candidates for a later measured residual chain.

## Verification

Committed fixture pair derived from the approved slicing control
`tests/parity/3mf-resource-vertex-defaults/control.3mf`, changing only
`3D/3dmodel.model` to add the unknown elements as resources siblings of
the known object. A public Native-backed parity test slices fresh Native
(`--slice 0 --outputdir`) for control, positive, and a positive repeat,
then runs validated Ares API and bare CLI and requires complete
generator-only byte equality plus raw API/CLI equality in both official
and seeded lanes. RED is the target admission failure; GREEN must preserve
every complete stream.
