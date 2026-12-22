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

- `unit="inch"`: Native sets the `use_inches` out-parameter and, in its
  CLI, reuses the same flag as the `is_bbl_3mf` side effect
  (`OrcaSlicer.cpp:1723–1758`), which changes exactly two emitted config
  comments relative to Ares: Native emits
  `; different_settings_to_system = enable_prime_tower;;` where Ares emits
  `; different_settings_to_system = ;;`, and Native adds
  `; upward_compatible_machine = ` which Ares omits. The parity test normalizes
  only those two documented lines (replacing the first with Ares's line and
  removing the second) and compares every other normalized header, comment
  and motion byte plus the complete normalized result report. Ares
  deliberately does not import that accidental BBL profile-family
  classification; geometry is identical (Native never rescales AMF
  coordinates itself). AMF `use_inches` is parsed and exposed to the caller,
  but no config-header side effect is applied.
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
