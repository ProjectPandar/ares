# Loaded 3MF mesh repair counter records

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads each `<mesh_stat>` element as a complete tuple of five repair counters. The attribute reader initializes absent values to zero (`src/libslic3r/Format/bbs_3mf.cpp:552–557`). The volume handler replaces the tuple on every record in document order (`:4554–4560`). A later record with omitted attributes therefore clears the corresponding earlier counters. With no record, the volume starts with zero counters.

In `project/model_settings/part_metadata.rs`, accept each `mesh_stat` child and replace the current `PartSettings::mesh_stat`. Default the five attributes independently when decoding `MeshStatistics`. This rule covers repeated records and omitted attributes on otherwise valid counter records. Supplied counters use the existing unsigned integer decoder.

A fresh volume passes the final tuple to mesh construction (`bbs_3mf.cpp:5330`). The sliced writer emits the live mesh counters (`:8415–8422`) through the [existing mesh statistics path](saved-mesh-stat.md). A reused mesh gets its owner's counters from that same path.

## Verification

Run seven independent public CLI tests in both pinned Native lanes. Rewrite only `Metadata/model_settings.config` in a synthetic one-part project, then run `--slice 1 --export-3mf`. Inspect exactly one saved `mesh_stat` element with all five attributes. Compare the saved resource graph, part matrix, world geometry and ordered motion across the two producers.

The tuple order is `edges_fixed`, `degenerate_facets`, `facets_removed`, `facets_reversed`, `backwards_edges`. A stands for `(2,3,5,7,11)` and B for `(13,17,19,23,29)`. The partial record supplies only `facets_removed=31`.

| Input records | Saved counters |
|---|---|
| A followed by B | B |
| B followed by A | A |
| A followed by the partial record | `(0,0,31,0,0)` |
| The partial record alone | `(0,0,31,0,0)` |
| Absent | `(0,0,0,0,0)` |
| A alone | A |
| B alone | B |
