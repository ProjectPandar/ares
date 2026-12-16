# Plain 3MF geometry in an ordered slice

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
selects the load strategy by argument position in `src/OrcaSlicer.cpp`
lines 1724–1768. Each input requests a model and default instances.
Only a 3MF at position one also requests config and auxiliary files.
`src/libslic3r/Model.cpp` lines 467–472 and 493–507 dispatch to
`load_bbs_3mf`, reject failed or empty reads, set the source path and add
missing instances. `Format/bbs_3mf.cpp` lines 4171–4187 distinguish saved
Bambu Studio and OrcaSlicer projects using root metadata.

The importer creates objects in build order, attaches instances and then
constructs volumes (`bbs_3mf.cpp` lines 4378–4448 and 5212–5227). Keep
names, poses and printability. Ground each fresh object before the ordered
merge (`OrcaSlicer.cpp` lines 1924–1928, 1969–1981 and 4039–4056,
`Model.cpp` lines 805–811 and 1896–1921). Each merged copy receives new
object, volume, instance and layer profile IDs (`Model.cpp` lines 649–656,
1346–1354 and 3072–3084). The label in the stream can expose these IDs
(`Model.hpp` lines 1437–1444 and `GCode.cpp` lines 4250–4273).

An archive opens a backup path even for a model-only load (`bbs_3mf.cpp`
lines 1532–1536). Vector growth copies the earlier models and destroys
the originals. The first discarded archive starts the backup manager,
whose temporary model and wipe tower consume two IDs before the merge
(`Model.cpp` lines 231–237, `bbs_3mf.cpp` lines 9211–9213, 9560 and
9774–9776). Include that cost once if an archive was already present at
the last reallocation.

## Rust boundary

Extend the existing argument loop in `ares-cli/src/direct_stl/inputs.rs`
and the prepared `CliModel` batch in `ares-core`. Use the graph and object
assembly in `project/load/archive.rs` for plain geometry. Keep the saved
project controls separate. Reuse the ordered merge in
`project/domain/multipart/cli_stl.rs` and the constructor counts in
`project/domain/object_id.rs`. The STL-named command and plate types remain
compatibility shells for the shared slice action.

Include multiple positional inputs with plain geometry, paired preset
lists or defaults, repeated archives and multiple build objects. Defer
single archive dispatch, saved project ordering and retention, material
and preset import from projects, transform actions, inspection and export.

## Public CLI comparisons

Compare both Native references on the six orders of STL, OBJ and plain
3MF for selectors 0 and 1. Check repeated files, multi-object archives,
selector 2, forced and disabled placement, volume crossings and validation.
A missing path gives −3 and a broken read gives −6 at plate 0, even with
an unmatched selector (`OrcaSlicer.cpp` lines 1725–1729 and 1999–2003).
Reverse malformed inputs to check the first path and reason. Compare exit,
exact stderr, output inventory, reports including triangle counts, and
whole G-code including labels. Exclude only elapsed fields and the
generated-by line.
