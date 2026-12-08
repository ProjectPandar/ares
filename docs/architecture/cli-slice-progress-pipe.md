# CLI slice progress over a named pipe

On Linux, top-level `--slice N --pipe PATH` sends progress to a listening FIFO for a saved 3MF. Use `N=0` to slice all project plates. One STL with explicit machine, process, and filament presets still supports `--slice 1`. Pipe I/O belongs to `ares-cli`; the existing slice routes and `SlicerContext` status callback supply the events.

## Upstream boundary

The reference is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/PrintConfig.cpp:12888` declares `pipe`. `src/OrcaSlicer.cpp:271–452,1628–1637` opens the writer on Linux and publishes newline-delimited JSON. An empty pipe operand disables the writer. Opening is nonblocking with bounded retries.
- `OrcaSlicer.cpp:1749–1768,4903–4905,6459–6462` loads the saved project and announces loading completion and preparation. `direct_project` and `slice_plates` emit these command milestones after their project/preset load and before slicing.
- `OrcaSlicer.cpp:7054–7077,7240–7243,7295–7299,8112–8119` starts progress for each plate after prechecks, reports plate completion after publication, and resets the plate metadata for command success. The existing saved-project plate loop (`ares-core/src/project_slice/cli_plates.rs`) supplies each plate start for `--slice 0`; `ares-cli` reports when the existing sink publishes the plate. The selected-plate route uses the same progress state with the actual one-based plate index and count `1`. Regular percentages come from the ported `PrintBase::set_status` counterparts, including mesh slicing (`PrintObjectSlice.cpp:892`).
- `OrcaSlicer.cpp:300–337,369–403` resets plate progress on entry, suppresses non-increasing plate percentages, and computes total progress. For count `1`, truncate `3 + 0.9 * plate_percent`. For count greater than `1`, truncate `3 + ((plate_index - 1) * 90) / plate_count + (0.9 * plate_percent) / plate_count`, preserving the upstream floating-point evaluation. Outside a plate, the total follows the command percent without decreasing. Each record has `message`, `plate_count`, `plate_index`, `plate_percent`, and `total_percent` in sorted-key order. Successful completion resets to `(0, count)`, emits both percentages at `100`, then closes the writer.

## Scheduling and scope

The pinned Native consumer (`OrcaSlicer.cpp:342–367`) reads a single pending slot. Two updates can occur before it takes the slot. Repeated runs in official and seeded lanes produced different streams with the same final record. Ares emits each update admitted by the progress state machine in call order, corresponding to a Native schedule that consumes every pending update. An unavailable or disconnected FIFO leaves slicing independent of the pipe. The progress callbacks run at the command and slicing transitions that supply the message and percent.

This covers successful saved 3MF slicing and the existing direct STL route with a draining reader. Warning records, failure-stream parity, and long-message truncation remain out of scope. Saved-project streams reject `--strict` and warnings rather than silently dropping warning records. A failed slice retains its error and does not emit command success.

## Verification

In each reference lane, run the same input through fresh Native FIFOs before Ares. Use a two-plate saved project for `--slice 2` and `--slice 0`, and retain the original direct STL fixture. Parse each line as one JSON record. Every Native stream must be an ordered subsequence of the Ares stream, with an equal final record. Compare output inventories, full G-code disregarding the generator banner, and complete result reports disregarding elapsed times, including same-engine runs with `--pipe` omitted.
