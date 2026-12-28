# Mixed CLI load of a BBL-family model with trailing non-BBL inputs

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:1724-1768,1940-1985`: each positional input is read into one merged `Model`; a BBL-family first 3MF keeps repeated build items on the same `ModelObject` (`bbs_3mf.cpp:2140-2188,4361-4392`), while later non-BBL inputs set `need_arrange` and call `ensure_on_bed`.
- `bbs_3mf.cpp:7422-7426,7869-7874`: the writer emits every retained instance of the object as a separate build item; the trailing STL object is appended with its own mesh resource.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/geometry/load/build.rs::build_plain_load` uses the first input's BBL-family flag (`PlainEmbedded::bbl_family` or `ProjectDocuments::bbl_family_3mf`) when deciding whether an object must have exactly one instance. Non-BBL inputs are already split by the loader (`load/assemble/split.rs`); BBL-family objects retain every repeated build item and are written as multiple instances.
- `geometry/many.rs::prepare_plain` already loads the first BBL-family project with all its instances; only the single-instance guard rejected it after the trailing STL made `ground` true.

## Included and Deferred Behavior
- **Included:** `bambu-future-format.3mf` and `bambu-versioned-components.3mf` followed by `cli-info/cube10-flipped.stl` (mirrored STL), unsliced `--export-3mf`; the BBL object keeps two instances, the component object shares the root-model mesh, and the extra STL becomes a fresh object, matching Native.
- **Deferred:** no change to non-BBL split-copy admission or sliced routes.

## Verification
Parity test runs both projects with the trailing mirrored STL and compares the complete archive against Native in both lanes.
