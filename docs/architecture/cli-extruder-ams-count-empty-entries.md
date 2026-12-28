# Empty `extruder_ams_count` entries

Upstream `get_extruder_ams_count` (`OrcaSlicer/src/libslic3r/PrintConfig.cpp:869-888`)
accepts an empty string as an AMS map with no entries: the loop inserts an
empty `std::map` for that extruder and continues. A vector such as
`["", ""]`, `["1#0", ""]`, or `[""]` is therefore valid configuration; the
CLI spelling `--extruder-ams-count=;` produces the same empty entries.

Ares's grouping context (`tool_ordering/filament_group/context.rs`) builds its
per-head AMS capacity by splitting each non-empty wire on `|` and `#`. It must
skip an empty wire, like upstream, instead of expecting `#` in it and panicking.
The fallback capacity clamp (at least one slot per head, and at least the
filament count when a filament switcher is present) then produces the same
capacity as Native, so Manual, Auto For Flush, and Auto For Match slice output
matches the original.
