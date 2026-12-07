# Height clearance for smooth timelapse snapshots

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) initializes
`TimelapsePosPicker` once per G-code export. `GCode.cpp:3412–3418` supplies
the plate offset and checks whether the template needs the picker.
`GCode.cpp:6549–6576` supplies the current head, photo head and current layer,
then publishes `timelapse_pos_x`, `timelapse_pos_y` and `has_timelapse_safe_pos`.
The picker compares extruder indices before the physical ID mapping used to
publish the template's head IDs.

`GCode/TimelapsePosPicker.cpp:37–42` initializes the integer difference between
the two configured head heights and identifies the liftable head. `:469–475`
routes smooth timelapse to `pick_pos_for_all_layer`. Its entry at `:585–599`
does the following in order:

1. Return the default position for by-object printing.
2. Use the configured height difference only when the current head differs
   from the photo head and the photo head is not the liftable one. Otherwise
   the difference is zero. Return the default position when the current layer
   is strictly below that threshold.
3. Reuse the cached all-layer position if present. An early return from either
   clearance check does not update the cache or bypass the next layer's check.

In `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos.rs`, `position`
will apply these checks before scoring a smooth snapshot and retain its
all-layer position in the export's picker state. The existing smooth candidate
calculation remains a temporary approximation of `:601–635`; this change does
not port its projection union or shared printable-area intersection. Traditional
picking keeps its current-layer clearance calculation (`:513–524`) and tower
exclusion. Snapshot scheduling and tower generation are unchanged.

Compare complete normalized G-code from the saved-project CLI in both OrcaSlicer
reference modes. Reuse the three-cube H2C 0.6 traditional project with its stock
snapshot template and active Type1 tower, changing only the timelapse mode to
smooth. The different-head snapshots cover layers on both sides of the height
threshold, with same-head snapshots interleaved. The matching smooth project
with an empty template still prints its tower without emitting snapshots; the
traditional and empty-template cases also retain their existing coverage.
