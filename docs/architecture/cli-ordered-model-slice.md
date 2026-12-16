# Ordered positional STL and OBJ slicing

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads a new `Model` for each positional path in argument order, including
repeated names. `src/OrcaSlicer.cpp` lines 1724–1768 and 1997–2008 check
existence and call `Model::read_from_file` before the next path. The first
missing path gives −3. The first unsuccessful read gives −6. Both errors
identify the path on stderr and publish only the report at plate 0.
`src/libslic3r/Model.cpp` lines 353–360 and 493–507 select the STL or OBJ
reader, propagate its reason, set the source path and add missing instances.

The CLI grounds fresh geometry and requests automatic arrangement
(`OrcaSlicer.cpp` lines 1924–1928 and 1969–1981). Lines 4039–4056 copy
objects into one model in file order, retaining poses, names and volumes.
`Model.cpp` lines 649–656, 1346–1354 and 3072–3084 give each copy its own
object, volume and instance identities. Include the constructor effects of
moving and copying models as the input vector grows (`Model.hpp` lines
1437–1444, 1593–1607, 1704 and 1758–1760). These identities can appear in
the model label header (`GCode.cpp` lines 4250–4273).

`OrcaSlicer.cpp` lines 5051–5065, 5343–5357 and 5958–6065 apply placement
to the merged geometry. Lines 6441–6446 and 6522–6533 apply the slice
selector. Precheck a crossing before applying the print config (lines
6551–6589). Validation can reject relative extrusion without a layer reset
or a collision with an exclusion area (`Print.cpp` lines 2254–2278 and
2744–2768). A G-code conflict can follow processing and precede export
(`Print.cpp` lines 3946–3964 and `OrcaSlicer.cpp` lines 7134–7138 and
7184–7193).

## Rust boundary

Extend `ares-cli/src/direct_stl/inputs.rs` to choose the reader at each
path. Keep filesystem errors and report publication in the CLI. The
STL-named command and plate types are compatibility shells. Reuse
`ImportedStl` and the indexed OBJ reader. In `ares-core/src/project/domain`,
extend `multipart/cli_stl.rs` to merge the prepared `CliModel` inputs using
`object_id.rs`. Keep STL clone counts and filament slots, the original
instance identity for a single model and the single OBJ placement path.
Only all-STL input uses the STL preset overlay. Send the merged model to
`project_slice/cli_stl.rs` for placement, selection, volume checks and the
existing print lifecycle.

Include direct slicing with both preset lists or neither and ordinary
untextured OBJ geometry. Defer archive input, CAD mixtures, additional
transform and repair actions, material import, inspection and exports.

## Public CLI comparisons

Run both Native references on stock printer presets and defaults. Use the
cube, wedge and stepped tower in both orders, repeated OBJ inputs and
three-file combinations. Check all plates, plate 1 and unmatched positive
selectors. Verify automatic, forced and disabled arrangement, −52 volume
errors, −51 and −64 validation, and −101 path conflicts. Vary the position
of broken or missing models, including two different failures in one
command. Compare exit, exact stderr, file inventory, report including
triangle counts, and every G-code byte apart from the generated-by line.
Omit only elapsed clock measurements in the report.
