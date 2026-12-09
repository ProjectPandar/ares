# H2C Auto For Match with no usable AMS filaments

At OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `ToolOrdering.cpp:1763–1764,1828–1829` dispatches BBL Auto For Match with configured multi-nozzle maxima to the Match solver. Positive effective counts do not select the branch. `FilamentGroup.cpp:1112–1127` flattens the per-head machine filament info and throws `EmptyAmsFilaments` if the list is empty. This precedes matching and the nozzle-level flush pass (`:1411–1423`).

Use that empty-list boundary in the existing static grouping dispatch, not in CLI argument handling. The headless project route has no usable tray records: Native CLI's synthetic records (`OrcaSlicer.cpp:6937–6969`) omit `tray_name` and `FilamentGroupUtils.cpp:106–155` drops them. AMS capacity, saved project filament slots and physical nozzle counts are not machine filament info. Do not fabricate trays or add a live inventory API. Build the list from the per-head machine filament input; if nonempty, preserve the existing unsupported refusal rather than enter a solver not qualified by a Native producer. Preserve unrelated grouping admission boundaries.

Surface the empty list as the existing typed slicing-failure family, with the selected plate and print metadata. The existing CLI failure mapping must emit exit `-100` (`156` on Unix), stdout `run found error, return -100, exit...\n`, and stderr `Empty ams filament in For-Match mode.\n`, with no G-code. Do not key the CLI mapping on the message.

## Witnesses

Use the original two-used-filament H2C refusal archive with project and plate mode changed (`--slice 1`), and four PLA with tower off and `Standard#1;Standard#1` or `Standard#1;Standard#3` (`--slice 0`). Both effective inventories retain configured maxima `[1,6]`. In Official and Seeded, run Native first and compare exact rejection stdio and exit against Ares CLI; require typed Ares API slicing failure. Paired Auto For Flush cases compare complete ordered Native/API/CLI output with existing normalization only. The four-PLA cases distinguish nozzle maps `1,1,1,0` and `3,2,1,0` without changing head map `2,2,2,1`.

These are authored archives, not connected-printer saves. The pinned GUI's Convenience Mode is source-reachable on a matching selected printer without a ready track switch (`FilamentMapDialog.cpp:239–244`, `FilamentMapPanel.cpp:690–716`). Its actual tray matching, dynamic mapping, and other grouping modes are outside this slice.
