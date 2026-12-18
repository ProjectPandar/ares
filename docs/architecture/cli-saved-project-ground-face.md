# Ground saved 3MF plate objects from the CLI

Admit `--ground-largest-face`, `--ground-face-normal=NX,NY,NZ`, and
`--ground-face-point=X,Y,Z` on the saved-project slice route that retains its
embedded presets (`ares --slice N --outputdir DIR PROJECT.3mf`). Apply them in
argv order together with `--scale`, `--rotate`, `--rotate-x`, and `--rotate-y`.
Keep the direct STL route and its single-selection admission unchanged.

## Native source and order

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths in this section are relative to `src/`.

1. `libslic3r/PrintConfig.cpp:13004–13030` declares the three ground options.
   `OrcaSlicer.cpp:8203–8227` collects explicitly supplied transform keys
   through `DynamicConfig::read_cli` (`libslic3r/Config.cpp:1865–1872,
   1910–1917`): each key keeps its first argv position and its last scalar.
2. The saved positive-plate importer admits the plate's objects before
   transforms (`OrcaSlicer.cpp:1757–1769`, `libslic3r/Format/bbs_3mf.cpp:2200–2222`).
   The `m_transforms` loop (`OrcaSlicer.cpp:4909`) dispatches every scheduled
   ground key in that order (`:5084–5132`), interleaved with scale and
   rotation. Ground flags are not mutually exclusive and each schedules its
   own operation.
3. For each ground operation, `Model::add_default_instances` runs, then every
   object instance is processed independently (`OrcaSlicer.cpp:5086–5125`).
   Candidate planes come from the object's model-part volumes transformed by
   the instance's linear matrix (`libslic3r/LayOnFace.cpp:21–160`). The
   selector chooses:
   - `--ground-largest-face`: the largest-area plane set within 0.1%, with
     ties broken by the most downward normal in world space
     (`:162–174`);
   - `--ground-face-normal`: the plane with the largest dot product against
     the normalized object-space direction (`:176–187`);
   - `--ground-face-point`: the first plane whose outline contains the point
     within 0.01 mm of its plane (`:189–215`).
   `lay_on_face` (`:216–242`) rotates the selected face normal onto world
   `-Z` while preserving the instance offset, then drops only that instance so
   its lowest point reaches `Z=0` (`OrcaSlicer.cpp:5118`).
4. An object with no eligible face is left unchanged with a warning. If the
   point selector misses every instance (`laid == 0 && missed > 0`), the
   command fails with `CLI_INVALID_PARAMS`, exit `254`, result code `-2`
   "Invalid parameters to the slicer.", an empty stderr, and the log line
   `Invalid params: ground_face_point: no face of any object contains the point`
   (`OrcaSlicer.cpp:5109–5114`). A malformed vector or zero normal fails the
   same way with `Invalid params: ground_face_normal expects three
   comma-separated numbers, got "..."` in the log (`:5088–5108`).
5. The plate check, optional packing, and final slice use the resulting
   instances (`OrcaSlicer.cpp:5291–5296,5619–5622,5814–5847,6011–6012,
   6441–6445`). Grounding does not force arrangement or change which objects
   are on the plate. `--slice 0` runs the same transform loop before slicing
   every plate.

## Rust destination

Extend the ordered saved-project transform sequence with a
`CliSavedProjectTransform::Ground(GroundFace)` entry. On the retained-preset
saved route, include each supplied ground option with its first argv position
and parsed vector, alongside the existing scale and rotation entries. Accept
any combination of the four volume transforms and the three ground options,
in any argv order. Preserve the direct STL route and its mutual-exclusion
check; ground options remain outside the standalone STL volume transform
sequence.

Parse vectors as exactly three finite comma-separated numbers and reject a
zero normal. On the saved slice route, report malformed vectors and zero
normals through the existing diagnostic log with the invalid-parameter
report and empty stderr, before loading or slicing. Leave other routes on
their existing channel.

Apply each ground entry in sequence to the scoped objects loaded by
`project_slice/state.rs`. Reuse
`crates/ares-core/src/plater/lay_on_face.rs` and
`crates/ares-core/src/plater/lay_on_face/ground.rs` for candidate planes,
selection, normal rotation, instance drop, and no-face behavior; do not add a
second face geometry implementation. Iterate every default-instanced object
and instance, preserving offsets and leaving objects with no eligible face
unchanged. If a point selection misses every instance, return a dedicated
slice error mapped to the invalid-parameter report, exit `254`, and the
above log line. Keep the existing result and G-code publication path.

## Public verification

Stage the synthetic notched prism in a saved project with stock Snapmaker U1
presets and the saved plate record from [saved-project scale](cli-saved-project-scale.md#public-verification).
Run both engines on the same saved bytes and argv with `--slice 1 --outputdir
out` unless noted. Use the official and seeded lanes and compare full ordered
G-code after only the existing producer/vendor timestamp normalization.

| Added options | Native XY extent (mm) | Native layers |
| --- | --- | --- |
| Omitted | 28 × 12 | 10 |
| `--ground-largest-face` | 28 × 12 | 10 |
| `--ground-face-normal 1,0,0` | 2 × 12 | 140 |
| `--ground-face-point 0,-6,0` | 28 × 2 | 60 |
| `--rotate-x 30 --ground-largest-face` | 28 × 12 | 10 |
| `--rotate-x 30 --ground-face-normal 0,1,0` | 28 × 2 | 60 |
| `--scale 1.5 --ground-face-normal 1,0,0` | 3 × 18 | 210 |
| `--ground-face-normal 1,0,0 --scale 1.5` | 3 × 18 | 175 |
| `--ground-largest-face --ground-face-normal 1,0,0` | 2 × 12 | 140 |
| `--ground-face-normal 1,0,0 --ground-largest-face` | 28 × 12 | 10 |
| `--ground-face-normal 1,0,0` with `--slice 0` | 2 × 12 | 140 |

Confirm that the transformed Native streams differ from omission for the
normal, point, rotation, and scale cases, and that reversed argv orders
produce distinct Native layers. `--ground-face-point=1000,1000,1000` and
`--ground-face-normal=0,0,0` must match Native at exit `254`, report
`return_code: -2`, empty stderr, `out/result.json` only, and the diagnostic
log line. Before the change, Ares drops explicit ground selection on the
saved route (or rejects multiple ground options at argv), and the malformed
normal uses stderr. Do not commit Native outputs.
