# Seed wipe-tower positions on fixed assembly-list plates

Upstream: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). This extends [CLI model assembly](cli-assemble.md) for STL list plates with `need_arrange: false`.

## Fixed-list position seed

- `OrcaSlicer.cpp:4248–4256` checks that both `wipe_tower_x` and `wipe_tower_y` are present in the combined input before FFF defaults fill absent keys. Capture that condition from the composed inputs, not the resolved coordinate values. Explicit `(15,220)` counts as supplied, but either axis alone does not.
- `OrcaSlicer.cpp:5564–5606` translates objects into the plate's grid cell and, after resolving the print sequence (`:4525–4537`), seeds both coordinates only for a non-belt, by-layer fixed plate with more than one distinct manifest filament and no supplied pair. Use the shared printer-structure defaults from `slic3r/GUI/PartPlate.cpp:143–149` and apply the base 1 mm minimum (`libslic3r/libslic3r.h:100`): i3 `(1,250)`, other structures `(165,250)`. Do not require `enable_prime_tower` for this initialization and do not add a second default table.
- Initialize only qualifying entries, in manifest order, before slicing any selection. `libslic3r/Config.hpp:449–469` extends each vector using its first entry before setting the target index. Keep nonqualifying entries and explicit pairs unchanged by this seed. Reuse the ordinary tower settings and G-code serializer; `libslic3r/GCode.cpp:8370–8378` emits both the selected value and the full vector. Do not patch the footer independently from slicing settings.

Keep arranged plates on their existing [tower estimation path](cli-assemble-list-arrange.md). This seed does not change the active-tower fit and relocation at `OrcaSlicer.cpp:6480–6509`, geometry, other CLI routes, or print sequence resolution.

## Verification

Use a two-filament by-layer fixed STL plate with tower emission disabled, first without coordinates, then with each one-axis variant, a complete pair (including the ordinary defaults), and a non-i3 printer structure. Compare full normalized G-code and report, output inventory and status. The single-material fixed, mixed by-object fixed and mixed arranged controls keep matching. In a two-plate `[same-color, mixed]` fixed list, either selection emits X `[15,1]` and Y `[220,250]`, with the selected value taken from that plate's entry.
