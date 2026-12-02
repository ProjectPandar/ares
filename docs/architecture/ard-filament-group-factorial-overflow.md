# Auto For Flush factorial overflow

`src/libslic3r/FilamentGroup.cpp:215–243` (OrcaSlicer v2.5.0,
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) multiplies the factorials of the
sizes of equivalent nozzle classes. Both the individual factorials and
their product use signed `int` at lines 236–240. An equivalent class of
13 nozzles overflows, as can a product of smaller factorials.

Stock H2C has counts `[1,6]`, so its largest divisor is `6! = 720`.
With empty `extruder_nozzle_stats`, the engine expands the configured
`extruder_max_nozzle_count` directly into sequential nozzle IDs
(`GCode/ToolOrdering.cpp:1506–1527,1640–1647`, `MultiNozzleUtils.cpp:25–40`).
`PrintConfig.cpp:8942–8945` sets no upper bound on this option beyond the
integer type. `extruder_nozzle_count` is registration-only
(`PrintConfig.cpp:6346–6356`). A saved H2C project with Standard nozzles,
empty inventory and `extruder_max_nozzle_count = [1,13]` produces one
class for nozzle zero and another for the thirteen remaining nozzles.
With two used filaments, the raw combination count is `14² = 196`, so the
10,000,000 early exit does not prevent `13! = 6,227,020,800` overflowing
`INT_MAX = 2,147,483,647`. With `[4,12]` and distinct volume types, the
nonzero nozzle IDs instead produce classes of size 3 and 12. The raw
count for two filaments is 256 and `3! × 12! = 2,874,009,600` also
overflows.

Ares treats an unrepresentable divisor as ineligible for small enumeration
and returns the existing unsupported automatic grouping error. The
`[1,12]` H2C-derived witness uses the same empty-inventory path with
`12! = 479,001,600`, a representable divisor, and compares complete
G-code from Native, Core API and CLI.
