# CLI wipe-tower footprint log record

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) validates the
generated Type1 rib wipe-tower footprint near the end of
`Print::process` (`src/libslic3r/Print.cpp:5625-5644`). The bottom polygon
stored in `m_wipe_tower_data.wipe_tower_mesh_data->bottom` already includes the
brim and rib offset. Upstream rotates it by
`wipe_tower_rotation_angle` and translates it by the selected plate's
`wipe_tower_x` and `wipe_tower_y` values (`:5629-5632`), then intersects it
with `Print::get_extruder_shared_printable_polygon()` (`:5633`).

When the shared printable polygon set is non-empty and the footprint is not
fully contained in it (`:5634`), Native computes the bounding boxes of the
placed footprint and printable polygons (`:5635-5636`) and writes an error
record before throwing `Slic3r::SlicingError` (`:5637-5640`):

```
wipe tower footprint [<fp.min.x>,<fp.min.y>]-[<fp.max.x>,<fp.max.y>] leaves printable [<pr.min.x>,<pr.min.y>]-[<pr.max.x>,<pr.max.y>]
```

The eight coordinates are `unscaled` doubles (`src/libslic3r/Point.hpp:697-700`),
so the Normal and Large Bed lattice scaling factors (`src/libslic3r/libslic3r.h:65-80`)
are converted back to millimetres before formatting. `boost::format` inserts
each double with the default stream state (precision six, general format).
The caught slicing exception at `src/OrcaSlicer.cpp:7280-7285` subsequently
writes the generic `found slicing or export error for partplate N` record.

The exclusion-area check follows the printable-area check (`Print.cpp:5642-5644`)
and does not emit the footprint bounding-box record.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/geometry/bottom.rs::Data::validate_printable_bottom`
reproduces the same placed footprint, shared printable polygon set, difference
test, and exclusion check. Its printable-area branch currently returns
`SliceError::Slicing` with the matching message, which
`crates/ares-cli/src/diagnostics.rs::project_slice_error` turns into the
caught-slicing log record. The footprint bounding-box line is missing.

The saved selected, all-plates, and sliced-export routes reach
`project_slice_error` through
`crates/ares-cli/src/failure/slicing.rs::selected_failure`,
`crates/ares-cli/src/slice_plates.rs`, and
`crates/ares-cli/src/export_3mf/saved.rs`. The raw route reaches it through
`crates/ares-cli/src/direct_stl/plates.rs::slice_failure`.

## Change

Add a dedicated `SliceError` variant carrying the existing slicing metadata,
the unchanged message, and the preformatted footprint record computed from
`BoundingBox` extents and the existing default-double formatter. Construct
that variant only in the outside-printable branch of
`validate_printable_bottom`, after the difference test succeeds and before
the exclusion check.

In `DiagnosticLog::project_slice_error`, log the carried footprint record
before the unchanged generic found-slicing line. Keep the variant in the same
failure-family, display, export, and report handling as `SliceError::Slicing`
so exit status, stderr text, result report, and artifact inventories remain
unchanged. `--debug 0` suppresses both records through the existing
diagnostic sink, and `--logfile` redirects them together.

## Scope and deferrals

Included: the `Print.cpp:5637` footprint bounding-box record for the Type1
generated-rib outside-printable refusal on selected, all-plates, and
sliced-export saved-project routes; exact unscaled coordinate spelling;
preservation of the generic caught-slicing record after it.

Deferred: exclusion-area tower refusals, other wipe-tower geometries, any new
arrangement or footprint changes, and the deferred sibling log records not
covered by this change.

## Verification

Extend `crates/ares-cli/tests/orca_parity/cli_debug_logfile/slicing_refusal.rs`
with the `type1-generated-footprint/fillet-off.3mf` selected, all-plates, and
sliced-export cases, comparing the complete `00000.log` bytes against Native
and keeping the existing plain tower-clearance control. Run the parity tests
in both official and seeded lanes.
