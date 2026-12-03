# Loaded part source metadata

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) assigns `source_file`, `source_object_id`, `source_volume_id`, and `source_offset_x/y/z` in metadata order (`src/libslic3r/Format/bbs_3mf.cpp:5440–5455`). The last occurrence of each key wins independently. IDs use `atoi` and offsets use `atof`: the bounded inputs here allow leading ASCII whitespace, a sign and a numeric prefix, and ignore the suffix. For example, ` +02suffix` becomes `2` and ` -0.25mm` becomes `-0.25`. The conversion flags `source_in_inches` and `source_in_meters` are true only for the exact value `1`; a later value of `0` clears an earlier `1`.

An unsliced scene save emits the loaded part provenance, not the first raw field. With a nonempty loaded filename it emits the basename and the five companion values in canonical numeric form (`bbs_3mf.cpp:8249–8259,8374–8387`). It omits false conversion flags and emits an active flag as `1` (`:8389–8393`). A save/reopen/resave preserves those values. An initially empty filename followed by an explicit filename must not suppress that filename or its companions. No full source path is written.

The full selected-plate CLI route (`--slice 1 --export-3mf` without minimum save) uses the same loaded provenance. Orca's `CLI::export_project` passes the loaded model and selected plate to `store_bbs_3mf` (`src/OrcaSlicer.cpp:8081,8377–8405`). For ordinary parts whose loaded source filename is empty, Orca uses the input filename and fills only unset (`-1`) object and volume IDs with their zero-based positions (`bbs_3mf.cpp:2360–2374`). Keep this fallback in the filename-aware CLI route; it does not apply to the bytes-only scene save. Apply canonicalization after the existing export admission checks; do not extend affine admission.

## Non-finite source offsets

Orca reads `source_offset_x/y/z` with `atof` directly into the part's source metadata (`bbs_3mf.cpp:5446–5451`). The winning value may be infinite or NaN. Save streams those same metadata offsets with the other provenance fields (`:8301,8374–8387`). Preserve `inf`, `-inf`, and `nan`, and write overflowing numeric prefixes in the same canonical form: both `1e999` and `1e999abc` become `inf`. A later finite assignment still wins. A missing source filename does not change the existing rules for emitting companion fields.

The scene save and full selected-plate sliced export must carry these values as metadata only. They must not enter transforms, mesh vertices, or slicing motion. Check decoded offsets after save, reopen/resave, and sliced export, and compare the sliced motion commands with a finite source-offset control. Finite formatting and the existing export admission gates remain unchanged.

## Saved export without full CLI slice context

For an admitted saved project, unsliced `--arrange 0 --export-3mf` also passes the loaded model to the same Orca writer (`src/OrcaSlicer.cpp:8081,8377–8405`). Apply the sequential source values and C numeric-prefix conversion described above (`bbs_3mf.cpp:5440–5455,5622–5637`). Write the basename, companion fields and active unit flag. With the saved input's filename available, an empty winning source filename falls back to that filename; only unset IDs receive zero-based indices (`:2360–2374`). Preserve this behavior on reopen and resave, including offsets whose winning prefix produces `inf`.

The `project/export/saved.rs` saved-model projection uses `PartSettings::source_provenance` populated by `SourceProvenance::read`, not a second parser over retained metadata. Pass the input filename separately from the checks that require full CLI slice context. The saved unsliced CLI and the `export_sliced_3mf` and `export_saved_sliced_3mf` saved-input library routes retain their filename validation and do not gain access to additional archive members or affine transforms. Full selected-plate context and minimum-save model omission remain unchanged.

Check saved unsliced CLI export and resave with canonical values, later duplicates, integer and decimal prefixes, an overflowing prefix, a source path, a later empty filename, and active and inactive flags. The decoded vertices, triangles, build transform and part matrix must agree with Orca and the archives must not contain G-code.

Implicit mesh offsets, mutually true conversion flags, reload/replace or other mesh editing with non-finite metadata, object-name path handling, and previews are outside this scope.
