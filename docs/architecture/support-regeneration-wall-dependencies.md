# Support regeneration after wall changes

## Upstream behavior

`8bb4fe76` adds `PrintObject::supports_depend_on_walls()` and marks
`posSupportMaterial` invalid when walls are regenerated for supports that
leave out bridges or use thick bridges (`Print.hpp:508-510`,
`PrintObject.cpp:1895-1915`). It also clears stale travel-lift overhangs
before regenerating supports and makes `bridge_line_width` invalidate
`posPerimeters` instead of `posPrepareInfill`.

## Ares correspondence

None. Ares is a stateless byte-in/options slicing pipeline without a
persistent `PrintObject` step graph or incremental `Print::apply`/`process`
re-slicing: every slice rebuilds walls, infill and supports from the raw
layers, and travel-lift overhangs are recomputed locally from the current
layer data (`gcode_emit/motion/auto_lift/detect.rs`). The fresh-slice result
that upstream restores is the only path Ares produces.
