# Ramming customization dialog (TODO 860)

Source: `WipeTowerDialog.cpp:65-236`, `RammingChart.cpp`, `RammingChart.hpp`.
Opens from Filament settings → Multimaterial → Ramming parameters → "Set…"
(`Tab.cpp:5105-5118`).

## What the user sees

| Part | Text / range | Source |
|---|---|---|
| Title | Ramming customization | `WipeTowerDialog.cpp:66` |
| Warning first | "Ramming denotes the rapid extrusion just before a tool change..." expert-level warning | `:87-95` |
| Chart | 480×360 chart with draggable points and "For constant flow rate, hold Ctrl while dragging." | `:122-144`, `RammingChart.cpp:21-139` |
| Total ramming | Time ms, 0–5000, step 250 (default 3000); Volume mm³ disabled, 0–10000 | `:176-180` |
| Ramming line | Width %, Spacing %, both 10–300 (default 100) | `:181-186` |
| Buttons | OK, Cancel (window close = Cancel) | `:72-86` |

## Rules

- **Read** (`:112-127`): first two floats are line width multiplier and spacing multiplier;
  following floats are the speed samples; after `|` pairs `x y` are the chart buttons.
  The chart width/height is `0.25 * speed_count` × 60 (`RammingChart.hpp:28`).
- **Write** (`WipeTowerDialog.cpp:222-235`): width and spacing, then
  `get_ramming_speed(0.25f)` speeds, `|`, then every button `x y`.
- **recalculate_line** (`RammingChart.cpp:211-310`): buttons are converted to integer
  screen points on the fixed 430×310 chart grid (x 50..=479, y 0..=309 at 100 % scale;
  `math_to_screen` truncates to int before the sign change), duplicate x and points past
  the right edge are dropped; sorted by x. Cubic spline with zero first derivative at both
  ends through the remaining points. Values are cut to int (`m_line_to_draw` is
  `vector<int>`), left of the first button flat at the first y, right of the last flat at
  the last y, then clamped to -1..=308. Cumulative volume integrates the drawn columns
  using the visible width/height scale.
- **recalculate_volume**: volume is recomputed inside `recalculate_line`
  (`m_total_volume`, `:213`, `:302`); there is no separate body.
- **get_ramming_speed** (`:312-325`): `round(visible_width / sampling)` segments; each speed
  is the average of the screen y converted back to math y at the segment ends.
- **Mouse**: `manual_points_manipulation = false` and `fixed_x = true`
  (`RammingChart.hpp:62-64`). Only left click on an existing button starts a drag; motion
  changes only that button's y (`fixed_x` keeps x); double click and right-click deletion are
  disabled; leaving the chart ends the drag; drag y moves the button in math units.
- **Ctrl** (`RammingChart.cpp:154-191`): `m_uniform` is true only when Ctrl is held at
  left-down; every point moves to the SAME height as the dragged one
  (`b.move(0, new_y - b.get_pos().m_y)`), i.e. constant flow rate, not a common delta.
- **Time change** (`RammingChart.hpp:35-40`, `WipeTowerDialog.cpp:205-207`): x is rounded
  DOWN to a multiple of 0.25 s (`int(x/0.25)*0.25`); visible width becomes that time and the
  line/volume are recomputed. Points beyond the new right edge are left in `m_buttons` but
  dropped from the local spline/points array (`RammingChart.cpp:217-223`), so they do not
  contribute to the curve, volume or sampled speeds until the time is increased again.
  Width/Spacing changes only update the stored multipliers; Volume display updates from
  `EVT_WIPE_TOWER_CHART_CHANGED`.

## Number format

Written through `std::stringstream << float` (`WipeTowerDialog.cpp:227-235`), so default
6 significant digits, space separated, `|` attached after the last speed and a leading
space before every pair; read with `operator>>` float.

## Ares destination

- Core `crates/ares-core/src/profiles/ramming.rs`: `Ramming { width, spacing, samples,
  points }` is the JSON state (points keep full precision while the window is open; the
  text is written only by OK); `RammingEdit` covers width, spacing, time in ms and drag;
  fewer than two points in reach produce no speeds. Arithmetic matches the original's
  `float`/`double` types, pixel ratios and volume rounding.
- One WASM function takes the parameter text, moved point (index + y, Ctrl flag) and the
  time and returns `{ line, speeds, volume, parameters }`; the page only draws an SVG chart
  and sends the drag.
- OK always rewrites the text from the sampled line, even without an edit; there is no
  byte-for-byte round trip of the legacy default text. Tests compare with original reference
  texts: OK without change; one point dragged up; same with Ctrl; Time 2500 → 2000 and
  2500 → 3000 ms; Width 120 → 121.
