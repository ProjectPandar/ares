# Vertex numbering in repaired saved projects

## Repair sequence

OrcaSlicer 2.5.0 takes closed shells before cleaning the remainder
(`MeshRepair.cpp:340–365,1080–1088`). For that remainder, `clean_soup`
merges exact coincidences and discards degenerate and duplicate faces.
It then visits the retained triangles in order, assigning consecutive
indices as it first sees each corner's vertex (`:421–451`). Welding can
trigger another cleanup (`:1090–1095`). The repair units use this point
order before orientation, hole filling and the final halfedge traversal
(`:265–284,1028–1072,1168–1179`).

Use the same traversal as the border weld to order the points of a
cleaned soup. Preserve the original vertex order for shells taken
unchanged. Carry the resulting indices into saved volume geometry
without changing the face provenance used for painting. Saved 3MF
export writes the volume's vertex table and triangle indices directly.

`split_shells` calls `collect_garbage` before it copies the smaller shells
out (`:302-337`). That moves the last live vertex into each gap left by a
removed or unused vertex, and the copies list their vertices in the order
that results. Fill the gaps first, then copy.

## Integration base

The two parents of `6003327eea` are the repair changes on
`1a6fd65097` and the saved export `ea9210fd31` on `bca5b71f17`.
The repair series contains these successive changes.

| Repair through | Commit |
| --- | --- |
| Open soup orientation | `57272f0bc0` |
| Hole triangulation | `30bc098472` |
| Planar region joining | `6361e55587` |
| Boundary cuts | `f7b9a3ff16` |
| Border welding | `fdb91088ee` |
| Cubic hole triangulation | `42a0511c2b` |
| Open border stitching | `158cf9c690` |
| Empty repair result | `743db2d799` |

## Verification

Save an open cube with the Native CLI, then export that project with
repair enabled. Compare the decompressed object model member byte for
byte with Native. Check the ordered vertices and triangle indices too.
The repaired cube has twelve faces. Its first three vertices follow
input indices 0, 2, 1. A duplicate triangle on the closed cube also
triggers cleanup. A closed, unmodified cube and the open cube exported
without repair retain their original order.
