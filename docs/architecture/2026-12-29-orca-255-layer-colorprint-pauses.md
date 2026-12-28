# OrcaSlicer v2.5.5 libvgcode layer colors for pauses inside filament changes

## Upstream boundary

`e12a90fa` (`src/libvgcode/src/Layers.cpp:41-67`,
`src/libvgcode/src/Layers.hpp:42-67` v2.5.5) keeps the filament colors of a
layer whose pause or custom G-code belongs to a tool change. A pause with
no following tool change before the next extrusion still marks that
layer's color as unknown. The processor stores a pause of a filament-change
script just before the next extrusion, so either order (pause before or
after the tool change) is accepted inside the open-extrusion interval.

## Ares boundary

`crates/ares-vgcode/src/layers.rs` tracks open pause/custom-G-code layers
and the tool-change flag and exposes `colorprint_options > 0` to the
existing Viewer summary/color-print coloring. `ares-wasm` and the web
preview consume that viewer data unchanged; only the layer's gray/colored
projection changes.

## Included and deferred

Included: the `Layers::update_colorprint_options` state machine and its
public `Layers`/Viewer/WASM preview witnesses. Deferred: tower filament
accounting and belt open-edge processor changes owned by other packages.
