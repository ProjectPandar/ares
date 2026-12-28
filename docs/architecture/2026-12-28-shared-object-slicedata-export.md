# Shared-object slicedata export files

## Cause

`Print.cpp:3314-3357::is_print_object_the_same` compares each `PrintObject`'s
trafo and its `ModelObject`'s volume meshes, transforms, and config against
earlier print objects; shared objects do not slice again. Export iterates
print objects, skips any with `get_shared_object()`, and writes one cache file
per unshared print object using `obj->instances()[0]` for the identify id
(`Print.cpp:6708-6718`). It does not compare resolved layer-range candidates
or resolved region tables.

Ares `project_slice/shared.rs::SharedLayout::redirect_for` additionally
required `same_geometry_inputs`, comparing `layer_candidates`, `all_regions`,
and `gradient_volume_slots`. On
`object-layer-profiles/transform-group-ranges.3mf` the third source object's
two print objects reuse the first two objects' schedule sources, but their
own resolved layer candidates differ; sharing therefore did not redirect and
`capture` wrote `obj_16.json` and `obj_17.json` in addition to the native
`obj_14.json` and `obj_15.json`.

## Decision

Share decision ownership with the representative selected by
`shares_print_toolpaths` and transform equality, matching
`is_print_object_the_same`: drop the extra resolved geometry-input comparison
from `redirect_for`. Export then skips shared print objects and uses each
remaining print object's first instance identify id, while G-code object
labels stay unchanged.
