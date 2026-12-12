# FIFO progress harness synchronisation

## Source boundary

The `--pipe` progress channel is defined by the CLI callback manager in
`src/OrcaSlicer.cpp` (pinned upstream v2.5.0). Ares mirrors it in
`crates/ares-cli/src/progress_pipe.rs`; the parity harness that reads the
channel is `crates/ares-cli/tests/orca_parity/fifo_case.rs`, shared by the
belt brim fallback cases and the direct-STL progress-pipe cases.

| Upstream | Role | Harness consequence |
| --- | --- | --- |
| `OrcaSlicer.cpp:410-421` `start()` | `open(O_WRONLY\|O_NONBLOCK)`, retry every 20ms, give up at 50 tries (~1s), then slice pipe-less | writer spawn must follow a proven reader-open |
| `OrcaSlicer.cpp:342-368` `thread_proc()` | one callback thread serialises the latest single-slot state | stream contents depend on thread scheduling |
| `OrcaSlicer.cpp:370-403` `update()` | stores latest message, sets ready flag; a second update before wake overwrites the first | intermediate records may be coalesced away |
| `OrcaSlicer.cpp:7241` | per-plate `Slicing finished` update (100%) | final record carries the last plate index |
| `OrcaSlicer.cpp:7298` | after the plate loop, `set_plate_info(0, count)`; `:306` also resets progress to 0 | a late callback wake samples the reset fields |
| `OrcaSlicer.cpp:8114` | `All done, Success` update, then `stop()` joins the thread and closes the fd | EOF follows writer exit |

## Behaviour being pinned

1. **Rendezvous before writer spawn.** The reader side is opened (and
   provably held) before the writer process starts, so the writer's
   nonblocking open always finds a reader. Synchronisation is a readiness
   signal from the reader, never a timed wait.
2. **Reader completion anchored to writer exit.** The reader has no
   spawn-time deadline. Once the writer exits, the harness waits a bounded
   grace for EOF; expiry fails with the reader status. The writer keeps
   its existing 90s bound; no bound is raised. Reads go through the same
   nonblocking fd that rendezvoused in (1): `poll` reports POLLHUP only
   after a writer has connected and then left (kernel `pipe_poll` depends
   on the writer counter), so hangup cannot fire before the writer
   starts, and a zero-length read before hangup is not EOF. Collection
   drains input as it arrives and stops at a zero-length read after
   hangup; there is no second open to rendezvous.
3. **Final finished record.** Ares publishes synchronously in upstream
   order (`progress_pipe.rs` writes the finished record before resetting
   to plate zero), so Ares always emits `(plate_index = last plate,
   plate_percent = 100)`. Native samples the shared fields at callback
   wake time, so its final finished record is either that same record or
   the reset pair `(0, 0)` produced by `:7298` + `:306`; it may also be
   coalesced away entirely (already tolerated). The comparison therefore
   accepts exactly those two measured Native variants for the final
   finished record — same message, plate count and total — and stays
   exact for every other record. Ares must still emit `(last, 100)`
   exactly.

## Deferred

Porting the callback-thread coalescing itself. Ares writes records
synchronously; the ordering `:7241` → `:7298` → `:8114` is the intended
sequence and the only stable one to compare against.
