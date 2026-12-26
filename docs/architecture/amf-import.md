# AMF import for direct slicing

Status: implementation of fresh-input AMF reading for the CLI slicing path.
Upstream truth: OrcaSlicer v2.5.0 (`Format/AMF.cpp`, `Model.cpp`,
`Geometry.cpp`, `TriangleMesh.cpp`).

## Scope

Ares reads Additive Manufacturing Format inputs (`.amf`) in the same position
of the CLI loading sequence as Native: `OrcaSlicer.cpp:1723–1758` reads each
input model before plate selection, and `Model.cpp:465–472` dispatches AMF to
`load_amf` (`Format/AMF.cpp:1105`). The loaded model objects participate in
normal plate selection, arrangement and slicing.

Included:

- XML AMF (`Format/AMF.cpp:895`, expat element/character handlers at
  `:274`, `:472`, `:517`), including the `unit` attribute (parsed for
  `use_inches`; see deferral below).
- ZIP-wrapped AMF (`Format/AMF.cpp:1036`, `:958`): an input whose first two
  bytes are `PK` is opened as an archive and the first entry whose name ends
  case-insensitively in `.amf` is parsed. A missing entry leaves an empty
  model, which `Model.cpp:493–498` reports as empty input; archive or entry
  failures report a load failure.
- Objects (`<object id>`) become Ares `ProjectObject`s with one or more
  `ProjectVolume`s per `<mesh><volume>`. Object and volume `<metadata
  type="name">` name the object and volume (`Format/AMF.cpp:517–558`).
- Vertices (`<vertex><coordinates>`) and triangles (`<triangle><v1..v3>`)
  are parsed with C `atof`/`atoi` prefix semantics (`Format/AMF.cpp:330–470`).
  Per volume (`Format/AMF.cpp:556–766`): empty facet lists and indices outside
  the object's vertex list fail the load; indices are rebased to the referenced
  minimum; unreferenced vertices are compacted in first use order (`TriangleMesh.cpp:773`); faces are flipped when the signed
  volume is negative (`TriangleMesh.cpp:1479`, matches
  `project::indexed_winding`); and the volume is centered with its offset
  retained on the volume transform (`Model.cpp:2793–2809`, same rule as
  `ProjectVolume::indexed_model_part`).
- `<constellation>` instances (`Format/AMF.cpp:861–893`): objects are keyed
  by their string id in sorted order. The first instance in a referenced
  object writes to the original object; each further instance clones the
  object and clears copied instances. An instance with no constellation
  field set (`anything_set()`; `printable` alone does not count) adds no
  `ModelInstance`, and objects left without instances receive a default
  identity printable instance (`Model.cpp:805`). Set fields default offset
  `0`, rotation `0`, scale `1`, mirror `1`. The transform is applied in
  Native order offset, rotation, scale, mirror using `Geometry.cpp:491`,
  `:528`, `:565`: the rotation is `Rz(rz) * Ry(ry) * Rx(rx)`
  (`Geometry.cpp:365`); scale is a diagonal composed to the right of the
  rotation (`Geometry.cpp:377–388`); mirror signs are normalized to `±1`
  and multiply the diagonal scale columns.
- `ObjectID` allocation order for BBL `model label id` headers and object
  labels (`Format/AMF.cpp:296,861-889`, `Model.cpp:649-670,783-812,1267-1354`,
  `ObjectID.hpp:76-87`):
  - Unique `<material>` elements call `Model::add_material` (`Model.cpp:783-790`,
    missing `id` defaults to `"_"`), allocating 2 `ObjectID`s per distinct
    material ID (`ModelMaterial` + its `ModelConfigObject`); duplicate IDs
    reuse the existing material without allocating.
  - All parsed `<object>`s and `<volume>`s allocate before
    `AMFParserContext::endDocument()` (`Format/AMF.cpp:861-889`). In
    `endDocument()`, referenced objects are visited in sorted key order: the
    first `<instance>` populates the original object, while each subsequent
    `<instance>` clones the source object via `Model::add_object(*model_object)`
    (`+3` object + `14 * volumes` + existing source instances + `1`
    `layer_height_profile`), clears the copied instances, and then allocates a
    new instance ID if `anything_set()`. Finally `Model::add_default_instances`
    (`Model.cpp:805-812`) allocates a default instance for any object still
    without one.
  - Ares destination: `crates/ares-core/src/project/amf/{context.rs,model.rs}`
    track unique material IDs and exact `endDocument` / default-instance
    `ObjectIdCounter` allocations (plus pre-merge extra IDs for multi-input
    `cli_merge` in `crates/ares-core/src/project/domain/{object_id.rs,multipart/cli_stl.rs,multipart/cli_saved.rs}`).
- Invalid XML, wrong root elements, malformed structure, empty triangle
  sets and invalid indices fail the read. Native logs
  `AMF parser: Parse error at line <line>: <message>` to `00000.log`
  (`Format/AMF.cpp:927`); the upstream stop messages are
  `Found an empty triangle mesh` (`:635`) and
  `Found a malformed triangle mesh` (`:646`), and expat syntax failures use
  its `XML_ErrorString` (for the malformed-document fixture,
  `no element found`). Native then surfaces
  `Loading of a model file failed.` (`Model.cpp:493–498`, CLI catch
  `OrcaSlicer.cpp:1999–2002`, return code `-6` → exit 250). Ares emits the
  same diagnostic log line, stderr line and return code. An XML document
  that parses but yields no objects uses the empty-input message
  (`Model.cpp:493–498`) without a parser-error log line.

Deferred:

- `unit="inch"` out-parameter aliasing onto `is_bbl_3mf`: `Model.cpp:462-463`
  forwards the caller's `bool *is_xxx` pointer (which `OrcaSlicer.cpp:1758`
  binds to `&is_bbl_3mf`) into `load_amf(..., use_inches)` (`Format/AMF.cpp:941-942,1026`),
  which writes `ctx.m_use_inches` into `*is_xxx`. When an AMF declares
  `unit="inch"` (raw XML or ZIP-wrapped), Native unintentionally enters the
  `if (is_bbl_3mf)` branch (`OrcaSlicer.cpp:1759-1768`), rejecting a 2nd
  positional inch AMF with `CLI_FILELIST_INVALID_ORDER` (exit `252`),
  disabling auto-arrange (`need_arrange = false`) when 1st positional input,
  and triggering `disable_wipe_tower_after_mapping` (`OrcaSlicer.cpp:4323-4345`,
  emitting `; different_settings_to_system = enable_prime_tower;;` and
  `; upward_compatible_machine = `). Ares deliberately defers this accidental
  C++ out-parameter reuse bug rather than replicating `rc=252` or broken
  arrange/wipe-tower behavior on valid inch AMFs; geometry is identical (Native
  never rescales AMF coordinates itself), and the existing inch parity test
  normalizes only those two documented comment lines.
- `.amf.xml` is not accepted by Native either: `Model.cpp:486` rejects it
  with `Unknown file format: input file must have .stl, .obj, or .amf(.xml)
  extension.` (`return -6` → exit 250); Ares emits the same stderr line,
  report and exit code.
- Assemble-list AMF fails in Native at `construct_assemble_list`
  (`OrcaSlicer.cpp:823–1094`), logging
  `construct_assemble_list: unsupported file cube.amf, plate index 1,
  object index 1` to `00000.log` with empty stderr and `return -2` (exit
  254); Ares emits the same log, stderr, report and exit code. A positional
  assembly with AMF crashes Native; Ares never ports that crash path.
- STEP colours/materials and OBJ material/colour loading are separate
  chains; see `ard-0115-step-import.md` and the OBJ import spec.
- `--export-stl` AMF handling is a separate CLI export chain.
