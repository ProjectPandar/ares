# Literal XML attribute lookup in 3MF import

## Status and boundary

Implemented source-cited rewrite slice, based on Ares `de07bfa9e` and Orca
`345efec64c7b95a05ce5cf96df0dde66a158835c`. The reported browser import error
is reproduced only with synthetic archives; the user's archive is neither
requested nor used.

This slice ports the attribute-name selection rule of the upstream 3MF readers
into `crates/ares-core/src/project/xml.rs`, its attribute module, and the model
wire types in `project/model_xml.rs`. The current attribute namespace validators
are Ares scaffolding, not upstream behavior, and are removed rather than retained
as a compatibility fallback. Core remains byte-oriented and platform-neutral.

## Upstream ownership

All paths below are relative to `OrcaSlicer/src/libslic3r/Format/` at the pin.

| Document | Owning upstream rule | Rust destination |
|---|---|---|
| Main model and geometry resource models | `bbs_3mf.cpp:2610,2660,6110` creates Expat without namespace processing; `bbs_get_attribute_value_charptr`, lines 525–545, compares complete names using `strcmp`. Triangle consumers at 4023–4052 and the ObjectImporter triangle handler consume only their named attributes. | `project/xml.rs`, `project/xml/attribute.rs`, `project/model_xml.rs` |
| Model settings and slice info | `_handle_start_config_xml_element`, `bbs_3mf.cpp:3646–3687`, dispatches to config handlers; `_handle_start_config_object` at 4486 and `_handle_start_config_metadata` at 4577 obtain named values through the same helpers. The parser at 2610/2660 does not enable namespace processing. | Shared XML attribute handling; existing model-settings and slice-info wire types |
| Layer configuration ranges | `_extract_layer_config_ranges_from_archive`, `bbs_3mf.cpp:3053–3109`, uses property_tree and exact `<xmlattr>.id`, `.min_z`, `.max_z`, and `.opt_key` keys. Additional attributes are not enumerated or rejected. | Shared XML attribute handling; `project/layer_config_ranges.rs` |
| Relationships | `_handle_start_relationship`, `bbs_3mf.cpp:5153–5172`, requests literal `Target` and `Type` through the helpers; additional attributes do not participate. | Shared XML attribute handling; existing relationship wire types |
| Content types | `CONTENT_TYPES_FILE` appears at `bbs_3mf.cpp:220` and in the exporter at 6950, not as an importer attribute reader. Native does not impose an attribute allowlist on this part. | Remove attribute-level restrictions in the existing package reader; retain its package/content-type checks |

The adjacent legacy reader agrees on the selection mechanism:
`3mf.cpp:335,1009,1382` uses `XML_ParserCreate(nullptr)`, not namespace-aware
Expat. Its supported attribute vocabulary need not equal the BBS reader's.
This slice does not add legacy painting or format dispatch behavior.

The writer vocabulary also exceeds the Ares validator. In `bbs_3mf.cpp`,
`_add_mesh_to_object_stream` at 7593 and its triangle output at 7760–7825
write `paint_seam`, `paint_color`, `paint_fuzzy_skin`, `paint_supports`,
`paint_texture_0` through `paint_texture_7`, and `face_property` when present.
The corresponding constants are at 345–367. `_handle_start_item:4118–4134`
explicitly ignores thumbnail/partnumber-related attributes; model metadata
at 4142–4152 requests only `name`. Unknown names are not XML import errors.

## Non-negotiable decisions

1. Select an attribute by its complete spelling, including any prefix. An
   unrecognized attribute is ignored, whether unprefixed, bound to another URI,
   or carrying an unresolved prefix. Resolving a URI must neither reject an
   otherwise ignored attribute nor promote it to a recognized attribute.
2. Keep the existing recognized unprefixed fields. Production model paths are
   selected only by literal `p:path` on `component` and `item`, matching
   `PPATH_ATTR` at `bbs_3mf.cpp:327` and its consumers. Neither `other:path`
   with the production URI nor unprefixed `path` substitutes for `p:path`.
   Conversely, changing the URI bound to `p` does not change this spelling.
3. Do not merely remove the validators and pass the original XML to serde.
   `quick-xml` 0.41's `de/key.rs::QNameDeserializer::from_attr` discards most
   prefixes. That would alias foreign names to recognized fields, possibly
   producing duplicate-field errors or applying ignored paint/geometry values.
4. Use a private deserialization attribute view, built during the existing XML
   validation traversal. Preserve namespace declarations and unprefixed names;
   omit unrecognized qualified names from that view. Bridge the literal
   production path to a distinct internal serde field name, not to unprefixed
   `path`. Original `xml:*` attributes must not impersonate that internal field.
   This is field selection, not an admissibility allowlist: no unknown attribute
   causes rejection, and no alternate reader or legacy fallback is introduced.
   Original bytes remain unchanged for archive identity and provenance.
5. Validate the original attributes before ignoring them. Keep duplicate raw
   attribute checks, attribute-count limits, legal-character and entity checks,
   decoded-text accounting, document size/depth limits, DTD restrictions, and
   element/root validation. Attribute namespace admission is the behavior being
   removed; package and required-extension policies remain unchanged. The
   layer-range traversal below replaces its unsupported child-element rejection.
   In particular, keep XML `Name` well-formedness before field selection:
   quick-xml's attribute tokenizer scans names up to whitespace or `=` without
   enforcing the XML name grammar. Removing the model allowlist must not admit
   names such as `1noise` or `future:?noise` which Expat rejects. Validate the
   complete XML `Name`, not namespace-aware QName parts: a Unicode name and
   `future:1noise` are valid with upstream's non-namespace-aware parser.
6. Port the layer-range traversal at `bbs_3mf.cpp:3067–3105`, rather than keeping
   serde `deny_unknown_fields` as a separate element policy. Every child of
   `<objects>` is visited as an object, irrespective of its element name. Its
   literal `id` selects the object; an absent or invalid/nonpositive integer
   records `Found invalid object id` and continues before reading its ranges.
   Missing consumed fields inside that skipped entry must not cause an import
   error. `_BBS_3MF_Base::add_error`
   at 816 only appends to the error collection; `load_bbs_3mf` at 9578–9582 logs
   that collection and returns the importer's result without changing it.
   Actual Native exit, diagnostic and complete output determine the observable
   result of this recoverable input. Under an object, ignore children other
   than `range`; under a range, ignore children other than `option`; inside an
   option, consume its direct text and ignore child elements. Do not promote
   descendants inside ignored subtrees into ranges/options. Preserve literal
   `min_z`, `max_z` and `opt_key` selection and existing range association.
7. Undefined general entities, illegal literal characters, duplicate raw
   attributes and unescaped ampersands remain XML errors, backed by actual
   Native load rejection before checking Ares. The 1,024-attribute per-element
   limit is instead an Ares-only boundary for untrusted browser/API input: it
   bounds validation work and allocation for attribute-dense XML. Its rejection
   test does not claim Native parity.
8. Do not port upstream crashes or undefined behavior. An empty range config,
   with or without an ignored child, reaches
   `Slicing.cpp:243–258::layer_height_profile_from_ranges`, where
   `option("layer_height")->getFloat()` dereferences a missing option. Synthetic
   controls reproduce this downstream crash in both Native modes; it is not an
   XML rejection. Range-child acceptance witnesses therefore include a known
   `layer_height` option and compare complete output. Do not reproduce the crash
   or invent an Ares rejection for it.

## Failure modes and tests before production changes

Attach tests under the existing project XML/face-property parity family; do not
increase `crates/ares-cli/tests/orca_parity/runner.rs`. Modified Rust files remain
at most 400 lines. Use generated archives and record their source recipe and
SHA-256; no private/user inputs or hardcoded Native G-code are admitted.

The Native-first matrix, in both official and seeded modes, covers:

- Export-shaped neutral attributes: `paint_seam`, additional `paint_*` names,
  `slic3rpe:mmu_segmentation`, metadata `preserve`, object `partnumber` and
  `thumbnail`, BambuStudio/slic3rpe extension attributes, and `face_property`
  outside `triangle`.
- Generic unknown attributes on model, resources, mesh containers and build
  elements, including referenced geometry models.
- Foreign-prefixed known names with deliberately invalid values beside valid
  literal fields, proving that they are ignored rather than applied or
  deserialized twice. Include the existing prefixed-painted-attribute scenario
  and `xml:face_property`, whose old Ares-only rejection is unsupported.
- Unknown attributes and foreign-prefixed typed-name lookalikes in model
  settings, layer ranges, relationships, content types and slice info, wherever
  the fixture contains that document. Required unprefixed values remain valid.
- Literal production path, foreign-prefix production-URI lookalike, and
  unprefixed path controls, without altering unrelated required-extension policy.
- Existing malformed XML, entities, duplicate attributes, resource limits,
  package path traversal and required-value controls remain errors.

For each acceptance target, preserve successful live Native load/slice commands
and raw outputs before invoking the public Ares import/slice path. Establish
that the valid input fails in Ares before the change. After the change, require
the unchanged whole-output, generator-line-only comparator, public core and CLI
import, and an unchanged control. Registered or skipped tests alone do not
establish Native execution. Layer-range child variants cover all four nesting
positions; successful Native imports must match complete output, while rejected
imports must bind the captured Native failure.

Replace the unsupported rejection in
`ares-core/tests/painted_attribute_in_wrong_namespace_is_rejected.rs` and the
namespace/element rejection in `ares-cli/tests/orca_parity/project_face_property.rs`
with Native-backed acceptance/ignore coverage; do not preserve those assertions
as a second policy. Browser-specific automation is optional: public byte API,
CLI, and a `wasm32-unknown-unknown` check cover the shared import boundary.

## Deferred behavior

New paint-seam/texture interpretation, geometry-only import, model element
namespace policy, broader required-extension admission, numeric coercion, and
legacy-reader vocabulary expansion are outside this slice. Neutral paint
attributes establish acceptance without claiming new painting parity.

Geometry-only import must preserve Orca's hard parse failures as errors; a
failed XML parse does not authorize retrying the input as geometry.
