# Clone direct STL objects from the CLI

Accept `--clone-objects COUNT` on the top-level direct STL slice route.
Each positional STL has one signed count. A count at or below 1 preserves
its imported object. Higher counts add objects with the same geometry and
one-based suffixes on all their names. The requested arrangement runs on
the resulting objects before the selected plate is sliced.

## OrcaSlicer behavior

References are to OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`src/libslic3r/PrintConfig.cpp:13090–13094` declares a signed vector.
`src/libslic3r/Config.cpp:1865–1898` appends values when the option repeats.
`src/OrcaSlicer.cpp:1677–1690` requires the vector to match the input list
and requires a filament preset list. It reports invalid parameters before
loading inputs when either check fails.

`src/OrcaSlicer.cpp:1940–1967` selects the count during STL load. Counts
above 512 report invalid parameters. When the count exceeds 1, the loader
copies the object and names the result `name_1`, `name_2`, and so on.
Each clone is a distinct model object with new instance IDs. The loader
creates the original default instance in `src/libslic3r/Model.cpp:506–507`.
`Model::add_object` and `ModelObject::assign_new_unique_ids_recursive`
(`Model.cpp:649–669,1346–1354`) copy it with the object and preserve the
volume source names and geometry. Multiple input models merge after cloning
at `src/OrcaSlicer.cpp:4040–4055`.

## Ares integration

Use the existing signed list parsing convention in `crates/ares-cli/src/args.rs`.
A child module of `crates/ares-cli/src/direct_stl.rs` owns direct STL
admission and uses the existing invalid-parameters report path. Build
copies from the loaded geometry in `ares-core` before arrangement. Reuse
the STL project construction and instance identity allocation in
`crates/ares-core/src/project/domain/`. Preserve the input-file boundary
when assigning identities because several objects can come from one STL
input. The existing saved-project object selection slice owns archive
clone and skip options.

## Parity cases

Use the asymmetric STL on a centered bed with explicit presets. Check
count 1 against the retained-pose and arranged controls. Check count 2
with forced arrangement, including both named objects and complete
normalized output. Check that repeated signed values map to their respective
inputs in a two-STL slice. Compare exit status, inventory, and the stable
report for a mismatched vector size, omitted filament list, and count above
512. Run both CI reference profiles.
