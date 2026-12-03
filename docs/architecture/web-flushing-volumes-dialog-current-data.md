# The flushing volumes dialog opens on the current data

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **A press builds a new dialog.** The "Flushing volumes" button runs `open_flushing_dialog`
  (`slic3r/GUI/Plater.cpp:3336-3337`). That function constructs a new modal `WipingDialog` and shows it
  (`slic3r/GUI/WipeTowerDialog.cpp:273-278`).
- **The dialog reads the config at that moment.** The constructor sizes the table from
  `physical_filament_config_indices()` (`WipeTowerDialog.cpp:468`). `BuildTableObjStr` (`:541`) takes the colours, the
  multipliers and the matrix from `preset_bundle->full_config()` (`:335-345`).
- **An added slot is in the config before the next press.** `Sidebar::add_filament` adds the slot synchronously
  (`Plater.cpp:5826-5829`). So any press after an Add opens a table that includes the new slot.
- **The modal fixes the data while it is open.** Nothing can change the config until it closes, and OK writes the
  table back (`WipeTowerDialog.cpp:279-289`).

## Current Ares shell

- `FlushingVolumesButton` loads the dialog's data asynchronously (`loadFlushingVolumes`) whenever the session's
  slots, the selection, the overrides or the process draft change. While a reload is in flight it keeps the
  previous data, and the button stays enabled.
- A press then opens the dialog on that previous data. After an Add, that is the table without the new slot.
- `FlushingVolumesDialog` takes its slot count and Re-calculate values from the `data` prop on every render. It takes
  the shown and edited cells from the data it mounted with (`useState`). When the reload lands, the open dialog
  draws the new slot count over the old cells, read at the new stride: the wrong value in most cells, and empty
  cells past the old table.
- An OK from that state sends a matrix sized for the old slot count. The session rejects it, so the edit is lost
  without any message.

## Included behaviour

- **The press opens on the current data.** The button remembers which inputs its data was loaded for. A press opens
  the dialog only on data loaded for the current inputs. If the reload is still in flight, the dialog opens when it
  lands. This matches building the dialog from the current config at the press.
- **The open dialog keeps its data.** The dialog keeps the data it opened with until it closes. A later reload
  doesn't change an open dialog, as nothing changes upstream's modal while it is open.
- **Unchanged.**
  - The button's warning border and its enabled state still follow the last loaded data.
  - The dialog, its edits, OK, Cancel and Escape are unchanged.
  - Rust and the wasm API are unchanged.

## G-code expectation changes

None. The fix only changes which data the web dialog shows.

## Deferred

None.

## Verification

- **Browser E2E** (`web/e2e/flushingVolumesDialog.spec.ts`):
  - Open the two-slot X1C project and wait for the button's data. Press "Add one filament".
  - An init script holds every Web Worker message event at the browser's `onmessage` seam, from the commit that
    adds the new slot's swatch to the page. The app itself is unchanged.
    - The button's reload for three slots needs a worker reply, so it can't land before the press.
    - The test waits for the button to be enabled again after the slot edit and presses it. It then waits until the
      reload's reply has been held, and only then releases the held events, in order.
    - Every run therefore presses while the reload is in flight, as a user pressing right after an Add can. The
      held reply shows the press came first.
  - The dialog must be visible and show the three-slot table. Every cell, the diagonal included, must equal Save
    Project's `flush_volumes_matrix` times its `flush_multiplier`, rounded. These are the values `BuildTableObjStr`
    shows from the config (`WipeTowerDialog.cpp:335-401`).
  - Before the fix, the test fails on every run with the dialog open: it opens on the two-slot data, and once the
    reload lands it reads those cells at the three-slot stride.
  - The spec's other tests stay as guards.
- **Not compared with Native.** No G-code changes, and the expectation comes from Save Project's own keys.
