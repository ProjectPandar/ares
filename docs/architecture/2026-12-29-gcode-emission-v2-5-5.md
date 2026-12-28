# G-code emission v2.5.5 rewrite slice

Target: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
This slice ports package D of the 2.5.0 to 2.5.5 move. Each section names the
upstream file and v2.5.5 commit and the Ares destination boundary; tower and
sliver-layer hunks in `GCode.cpp` stay with package C.

## `ef8348ff` — omit `bed_temperature_formula` for non-BBL printers

- Upstream: `GCode.cpp:8397-8408 (v2.5.5)` `GCode::append_full_config`;
  `Print::is_BBL_printer` (`Print.hpp:1353-1354`).
- Ares destination: `options/config_export/writer.rs::write_config_block` and
  `options/config_export/full_config.rs::write_entries`; the caller already
  computes the printer identity used by the runtime tail.
- Included: the full-config config block omits `bed_temperature_formula` when
  the applied printer is not a Bambu Lab printer; Bambu Lab printers keep the
  key. Slicing still uses the option.
- Deferred: none.
