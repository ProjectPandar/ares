# Brim subtraction when `extruder_printable_area` omits a physical slot

## Boundary

`extruder_printable_area` is a grouped-point printer option
(`PrintConfig.cpp:692-696`) whose vector length is independent of the
configured physical nozzle count. `Print::get_extruder_printable_polygons()`
(`Print.cpp:4990-4999`) converts each configured entry into one polygon list
and does not pad the result to the physical extruder count.

`Brim.cpp:670-676` obtains this vector as `extruder_unprintable_area`, replaces
an empty vector with one whole-bed polygon per nozzle, and computes
`physical_extruder_count` as the larger of the nozzle count and the configured
area count. For each object, `Brim.cpp:687-704` resolves the object's physical
extruders and then loops over them with an explicit missing-slot guard:

```cpp
for (const size_t extruder_id : object_physical_extruders) {
    if (extruder_id >= extruder_unprintable_area.size())
        continue;
    const Polygons &bed_poly = extruder_unprintable_area[extruder_id];
    ...
}
```

The guard skips the per-extruder 30 mm bed-exterior subtraction whenever the
object's physical slot has no configured `extruder_printable_area` entry. On an
H2D with `master_extruder_id = 2`, `filament_map = [1]`, and `Auto For Flush`,
grouping publishes `filament_map = 2` for the single PLA filament. Passing the
single-entry override `--extruder-printable-area 0x0,384x0,384x384,0x384`
therefore selects physical slot index 1 while the configured vector has only
entry 0. Native exits 0 and produces the same toolpath as the saved two-entry
control, with only the echoed override line differing.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/brim/bed_area.rs::clip_plate`
converts `filament_map[logical_filament]` to a zero-based physical slot and
indexes `printer.extruder_printable_area.0[slot]` without checking the vector
length. For the H2D row above, slot 1 on a one-entry vector panics with an
out-of-bounds index before any G-code is written.

## Contract

Port the `Brim.cpp:697-699` skip into `clip_plate`: when the option is
nonempty and its configured length does not contain the object's physical
slot, do not compute or append that slot's bed-exterior border. Tower
exclusions and the caller-supplied `no_brim_area` still subtract from the brim
area, and collision-volume clipping still runs for any remaining area. The
empty-option whole-bed branch and the in-range two-entry control remain
unchanged.

The scalar nozzle-diameter grouping-error row
`--nozzle-diameter 0.6` is included as an already-passing control for the
post-grouping printable-slot validation shared by this fixture.
