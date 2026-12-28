# Saved 3MF plate metadata wipe-tower fields

Upstream authority: OrcaSlicer v2.5.0-beta `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`OrcaSlicer.cpp:8027-8040` constructs `BBoxData data;` without initializing its
`area` and `layer_height` fields (`ThumbnailData.hpp:49-57` has no initializers)
and writes that object for the wipe tower. The values are whatever the previous
stack use left there; the observed values are the previous object's
`area`/`layer_height`. `crates/ares-core/src/project/export/xml/plate.rs`
intentionally writes deterministic `0.0` values for those two fields instead of
emulating an uninitialized-read defect. This divergence is accepted and not
ported; the plate metadata geometry and the rest of the archive remain
compared.
