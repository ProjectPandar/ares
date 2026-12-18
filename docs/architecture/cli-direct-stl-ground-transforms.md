# Ground direct STL inputs and order their CLI transforms

Admit every supplied ground option (`--ground-largest-face`,
`--ground-face-normal=NX,NY,NZ`, `--ground-face-point=X,Y,Z`) on the direct STL
slice route and on the unsliced STL export route (`--export-3mf`). Apply the
ground options in argv order, interleaved with `--scale`, `--rotate`,
`--rotate-x`, and `--rotate-y`, across all loaded models. Remove the
mutual-exclusion check between ground options.

## Native source and order

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths in this section are relative to `src/`.

1. `libslic3r/PrintConfig.cpp:13004–13030` declares the three ground options in
   `CLITransformConfigDef`. `OrcaSlicer.cpp:8203–8227` collects explicitly
   supplied transform keys through `DynamicConfig::read_cli`
   (`libslic3r/Config.cpp:1865–1872,1910–1917`): each key keeps its first argv
   position and its last scalar. Ground options are scheduled in `m_transforms`
   like scale and rotation, so multiple ground options and mixed
   scale/rotate/ground invocations run in argv order (`:4909`). There is no
   mutual-exclusion check.
2. Each transform key applies to every loaded model before the next key
   (`OrcaSlicer.cpp:5069–5150`). Rotations dispatch to `ModelObject::rotate`
   (`libslic3r/Model.cpp:1958–1965`), which transforms volumes and recenters, so
   rotate-before-ground and ground-before-rotate differ.
3. Ground dispatch (`OrcaSlicer.cpp:5084–5132`) first parses the vector; a
   malformed vector or zero normal fails with `CLI_INVALID_PARAMS`, exit `254`,
   result code `-2` "Invalid parameters to the slicer." and the log line
   `Invalid params: <opt> expects three comma-separated numbers, got "..."`
   (`:5088–5108`). For each model, `add_default_instances` runs and every object
   instance is processed independently: candidate planes come from the object's
   transformed volumes (`libslic3r/LayOnFace.cpp:21–160`), the selector chooses
   the largest plane, closest normal, or containing point
   (`:162–215`), and `lay_on_face` (`:216–242`) rotates the selected normal onto
   world `-Z` and drops that instance to `Z=0`. Objects without an eligible face
   are left unchanged. Instance outcomes aggregate across all models for that
   option; `laid == 0 && missed > 0` fails with `CLI_INVALID_PARAMS`, exit `254`,
   result code `-2`, and the line `Invalid params: <opt>: no face of any object
   contains the point` (`:5109–5114`).
4. Transforms run before orientation and arrangement (`:5128` tooltip,
   `:5964–6012`), so `--orient 1` replaces the grounded pose and arrangement
   packs the resulting instances.

## Rust destination

Reuse the existing ordered-entry parsing and grounding code rather than duplicating it:
`DirectGroundArgs::saved_entries` yields each supplied ground option with its
first argv position and parsed selector, `SavedTransformArgs::resolve_order`
merges those entries with scale and rotation entries in argv order, and the
ordered entries remain `CliSavedProjectTransform::Ground(GroundFace)`.

Extend entry collection beyond the retained-preset saved-project slice route to
the direct STL slice route and the unsliced STL export route, and apply the
ordered entries in `direct_stl/inputs.rs` and `export_3mf/stl.rs` through one
shared operation over the loaded `ImportedStl` models. Iterate options in argv
order and models inside each option so ground outcomes aggregate per ground
option. Return the dedicated point-miss slice error when a point selector lays
no model, and report malformed vectors through the existing invalid-parameter
channel of each route. Keep the direct slice channel at stderr (Native writes
the same text to `00000.log`; that pre-existing channel difference is
unchanged) and keep the export route's `--logfile` diagnostic channel.

Admit any combination of scale, rotate, rotate-x, rotate-y, and ground entries
on the direct STL slice route and the unsliced STL export route that previously
admitted their non-ground transforms. A ground-only invocation stays admitted
wherever the direct STL route already applied a single ground option, including
with `--convert-unit` or route modes where orientation is forced. Preserve the
saved-project slice route behavior and keep other routes on their existing
admission and channel rules.

## Public verification

Stage the 20 × 20 × 40 rectangular prism with the Creality Ender-3 0.4 nozzle
flattened presets (`machine.json`, `process.json`, `filament-0.json`) and run
both engines on the same bytes and argv.

Direct STL slice argv template:
`--slice 0 --arrange 1 <options> --outputdir out --load-settings
machine.json;process.json --load-filaments filament-0.json prism.stl`.

| Added options | Native exit | Native layers |
| --- | --- | --- |
| Omitted | 0 | 200 |
| `--ground-largest-face` | 0 | 100 |
| `--ground-face-normal=1,0,0` | 0 | 100 |
| `--ground-largest-face --ground-face-normal=1,0,0` | 0 | 100 (distinct stream from reverse order) |
| `--ground-face-normal=1,0,0 --ground-largest-face` | 0 | 100 |
| `--rotate-x 30 --ground-face-normal 0,1,0` | 0 | 100 |
| `--ground-face-normal 0,1,0 --rotate-x 30` | 156 (empty first layer) | — |
| `--ground-face-point=999,999,999` | 254 | — |
| `--ground-face-normal=0,0,0` | 254 | — |

Unsliced STL export argv template:
`--debug 3 --logfile diagnostics.log --arrange 0 <options> --load-settings
machine.json;process.json --load-filaments filament-0.json --outputdir out
--export-3mf project.3mf prism.stl`.

| Added options | Native exit | Native archive |
| --- | --- | --- |
| `--ground-largest-face --ground-face-normal=1,0,0` | 0 | distinct from reverse order |
| `--ground-face-normal=1,0,0 --ground-largest-face` | 0 | distinct from forward order |
| `--rotate-x 30 --ground-face-normal 0,1,0` | 0 | distinct from reverse order |
| `--ground-face-normal 0,1,0 --rotate-x 30` | 0 | distinct from forward order |

Compare full ordered G-code, result report, and output inventory on the slice
route and archive members, result report, and stdout on the export route.
Confirm the 156 and 254 controls match Native at exit, report, and output
inventory without asserting which diagnostic file carries the identical text.
Before the change, Ares rejects two ground options at the mutual-exclusion
check, rejects ground plus rotation at the route admission check, and always applies a
single ground option after all transforms. Do not commit Native outputs.
