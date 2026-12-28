# Multi-agent workflow and recovery

Handoff document for the coordinator (COORD). It describes how COORD and the workers run, how
changes land on `main` through GitHub Merge Queue, and how to bring everything back after a
machine crash or reboot. It covers the process only. Current assignments are kept in the
coordinator ledger and the inbox, not here. Update this file whenever a workflow rule changes.

Machine-specific locations are written as placeholders:

| Placeholder | Meaning |
|---|---|
| `$COORD_DIR` | Coordinator state directory (outside the repository) |
| `$WORKTREES` | Directory that holds every worktree except the main checkout |
| `$EVIDENCE` | Worker logs and artifacts (never committed) |
| `$PI_SESSIONS` | pi session files, one directory per working directory |
| `<coord-machine>` | The machine that runs COORD; in `hc` commands, its hc machine name as seen from a remote machine |
| `<machine>` | A remote worker machine; in `hc` commands, its hc machine name |

## Roles

| Role | Agent | Name in herdr | Notes |
|---|---|---|---|
| COORD | Claude Code | (session root) | Assigns, reviews, decides, opens/enqueues PRs into Merge Queue. Sole reviewer. Places workers across machines. |
| Wn | pi, `magpie/auto/deepseek-flash`, `--thinking max` | `worker<n>` | One task per session. Runs on the COORD machine or on a remote machine (see Machines). |
| Batch assembler | one Wn, named in its brief | `worker<n>` | Cherry-picks accepted ranges onto the batch branch and builds the release landing. |
| WEB | Claude Code, `claude-opus-5-5`, effort high | `web` | Web/UI worker with its own long-lived worktree. Runs on the COORD machine only. |

Every pi worker starts a fresh session at each task boundary: COORD launches it from the task's brief
(see Assigning work). Resuming an old session (`pi --session`) is only for restarting after a crash.
COORD launches more workers when work queues up and kills a worker once its task is accepted and no
follow-up is queued. Only COORD signs `[COORD]`; workers write `[workerN] Wn -> COORD | …`.

## Locations

- The main checkout is the only worktree outside `$WORKTREES`. Never put worktrees in `/tmp`, which is
  wiped on reboot, or at the top level of the home directory.
- `$COORD_DIR` holds the coordinator state:
  - `inbox.log` (herdr only), which workers append to with `bin/notify.sh <name> "<line>"`, and `mark`, the last line read.
  - `inbox/`, the report files (premises, RRs) that inbox lines point to.
  - `watch-pids.txt`, the PIDs of long runs COORD waits for (`<pid> <name> <note>` per line).
  - The decision ledger, `b42-candidates.txt`. It records every RR, verdict, PR/Merge Queue landing, and user decision.
  - `TODO.md`, the work the user queued for after the current tasks. The patrol dispatches it when a worker frees up.
  - `briefs/`, the task briefs. `briefs/dynamic-worker-rules.md` is the onboarding brief for new workers.
  - `bin/`:
    - `notify.sh`;
    - `pin-runner.sh`, which pins each test to one CPU (`ARES_PIN_CPUS` / `ARES_PIN_OFFSET`);
    - `parity-control-set.sh`;
    - `rr-audit.sh`, the per-commit hygiene audit of an RR range;
    - the Monitor scripts `watch-turn-end-nudge.sh`, `watch-pids.sh` and `disk-guard.sh` (see Patrol);
    - the Orca launchers.
  - `parity-250.env` and `parity-seeded-250.env`, the official and seeded Native comparison environments.
  - `moonraker-250.env`, including `ARES_MOONRAKER_LEGACY_METADATA_PY` for Moonraker v0.9.3 metadata extraction.
  - `gcroots/`, the Nix GC roots for every local Native oracle build. A nightly GC deletes unrooted store paths.
  - `orca-cache/`, the shared persistent local Native output cache.
  - An upstream Orca history bare repository, used with `git --git-dir=… show <rev>:<path>`.
  - A rooted python3, always run with `-I`.
- `$EVIDENCE/<worker>/<task>/` holds worker logs and artifacts.

## Machines

Workers run on the COORD machine or on a remote machine. These rules hold in herdr and in Cindy.

- **Layout.** A remote machine uses the same absolute paths as the COORD machine for the main
  checkout, `$WORKTREES`, `$EVIDENCE` and `$COORD_DIR`, so briefs and env files work unchanged.
  - `$COORD_DIR` there holds the env files, `bin/`, `gcroots/` (every env-file store path, re-rooted
    with `nix-store --add-root`), the pinned upstream source checkout without `deps/` and `build/`,
    the official v2.5.0 AppImage (SHA-checked), an `inbox/` directory for report files, and
    read-only snapshots of `TODO.md`, the ledger and `briefs/`.
  - Store paths are copied with `nix copy -s --no-check-sigs --to ssh-ng://<user>@<host>`, which lets the remote
    machine substitute from the binary cache first. The user must be a nix `trusted-user` there.
  - The web/Playwright oracles are not mirrored: web and browser tasks stay on the COORD machine.
- **Toolchain.** Remote worktrees get Rust, nextest, wasm-bindgen, the Bun canary and `hk` from the
  repository Nix dev shell (`flake.nix`, loaded by direnv through `.envrc`). Every `cargo`, `bun`,
  `git commit` and `git push` runs through `direnv exec .` so that hooks find the same tools.
- **Before every remote launch**, COORD syncs `TODO.md`, the ledger, `briefs/` and any lead evidence
  the brief names to the remote `$COORD_DIR`, so the worker's dedupe sees the current state.
- **Placement.** COORD balances workers across machines by free CPUs. Each machine's usable CPUs are
  split into disjoint groups of 4, and each worker gets one group. On every machine, CPUs 0-3 are
  kept free for the system and for COORD hooks, and so are any CPUs the machine's notes reserve.
  Partial overlap with a group that is used only for short static runs is acceptable; full overlap
  is not.

## Running in herdr

These rules apply to workers in herdr-core terminals. Workers started by Cindy follow
[Running in Cindy](#running-in-cindy) instead. Both can be in use at the same time:

- A worker belongs to one of them, and a worktree has one writer. Before moving a task to the other
  one, stop the old worker and put its work on a pushed branch.
- `TODO.md`, the ledger, the briefs and the CPU groups are shared, so a CPU group in use in one is
  taken in the other.

### Terminals (`hc`)

Workers run in herdr-core terminals managed by `hc`.

- `hc ls` lists terminals and their status (working / done / blocked).
- `hc read <t>` shows the screen and history. Always read before sending: an open select dialog
  swallows the next Enter and picks option 1.
- `hc send <t> "<text>"` pastes the text and presses Enter.
- `hc keys <t> <key>` answers a dialog: send the option key, then Enter.
- `hc kill <t>` ends a worker.
- After COORD sends a message to a pi worker that is waiting in `goal_wait`, send `/goal resume` as a
  second message so the worker picks the first one up.

### Remote machines

Workers can run on remote machines. The herdr-core server on each machine runs that machine's
terminals; the COORD machine's `hc` reaches them over SSH and shows their status in herdr as if they
were local.

- **Registering a machine.** `hc machine add <machine> <user>@<host>` once; `hc machine ls` shows its
  state (`connected`), hc version, and `keeps_running_after_logout`. That flag must be true, which
  needs systemd linger for the user on the remote machine. Remote terminals then survive SSH drops
  and COORD restarts; the connection reattaches on the next `hc` call.
- **Addressing.** A remote terminal's address is `<machine>/<t>` (for example `<machine>/t2k`). `hc read`,
  `hc send`, `hc keys` and `hc kill` take that address unchanged. The remote server parses the
  OSC 7501 status sequences itself, so worker status (working / done / blocked) shows in herdr.
- **Commands and files.** `hc exec --on <machine> '<sh>'` runs a short command there; `hc file read
  --on <machine> <path>` reads a report file. Keep long or bulk transfers (rsync, `nix copy`) on one
  SSH ControlMaster connection with a bandwidth limit: a saturated uplink makes sshd penalize the
  COORD machine for login-grace timeouts.
- **Reporting back.** A remote machine has no `inbox.log`. A remote worker writes its report under
  `$COORD_DIR/inbox/` on its machine and sends one line with
  `hc send <coord-machine>/<COORD terminal> "[workerN] Wn -> COORD | <summary> | report <path>"`; COORD reads the file with
  `hc file read --on <machine> <path>` and logs the verdict in the ledger as usual.

### Launching a worker

Launch a worker for a task with a fresh session. Add `--on <machine>` for a remote machine, after
syncing the coordinator files there.
```sh
hc run --bg --outlive-parent [--on <machine>] --name workerN --cwd $WORKTREES/pi-cwd/<name> \
  pi --model magpie/auto/deepseek-flash --thinking max \
  "/goal Read $COORD_DIR/briefs/<task>.md and do the task. You are workerN. Use goal_wait while waiting for COORD; call goal_complete only after the RR is accepted."
```
Within about 10 seconds, read the pane to confirm the session is active.

### Recovery after a crash or reboot

1. **Services.**
   - Run `hc server status` and start the server if needed.
   - Run `hc ls` to see what survived.
   - The terminal host may have restored old worker processes on the same session files. Kill them
     before relaunching, so that no session has two writers.
2. **Coordinator.** Start Claude Code in the main checkout and resume the previous session
   (`claude --resume`). Then:
   - Recreate the patrol cron job if missing (see Patrol).
   - Arm the inbox Monitor (see Patrol).
   - Read the new inbox lines: `tail -n +$(( $(cat $COORD_DIR/mark) + 1 )) $COORD_DIR/inbox.log`.
   - Read the last ~50 lines of the ledger and check open PRs / Merge Queue (`gh pr list`, `gh run list --event merge_group`).
3. **Workers with an open task.** Relaunch each one with its previous session so it keeps its
   context; this crash restart is the only use of `--session`. Use the newest session file for that
   worker under `$PI_SESSIONS/<cwd-key>/`. Add `--on <machine>` for a remote worker; workers on a
   machine that did not restart are still running and need nothing.
   ```sh
   hc run --bg --outlive-parent --name workerN --cwd <worktree> \
     pi --session <session.jsonl> --model magpie/auto/deepseek-flash --thinking max \
     "Machine restarted. Re-check your worktree, branch and last step, then continue; report status to COORD."
   hc run --bg --outlive-parent --name web --cwd <web worktree> \
     claude --resume <id> --model claude-opus-5-5 --dangerously-skip-permissions --effort high \
     "Machine restarted. Re-check your branch and last step, then continue; report status to COORD."
   ```
   If the session's cwd no longer exists, pi shows a Continue dialog: run `hc keys <t> enter`.
4. **Workers without a live session.** Relaunch a fresh session from the brief, and only when the task is still open in the ledger.
   Check `hc machine ls`: every remote machine must be `connected`.
5. **Lost state checks.**
   - `/tmp` is gone, so any local run that wrote there must be redone.
   - Local Native oracles: every store path in the env files must exist and be rooted under
     `$COORD_DIR/gcroots/`.
     - A Native launch that fails with exit 255 and empty output means a store path is missing.
     - Rebuild it with `nix build -o $COORD_DIR/gcroots/<name>`.
   - Git, in the main checkout:
     - Run `git worktree prune`, `git fetch origin`, and `git pull --ff-only origin main`.
     - Verify local `main` equals `origin/main`.
   - Check active GitHub Merge Queue entries (`gh pr list --json number,state,mergeStateStatus,autoMergeRequest`); if a queued PR failed, diagnose, push the fix, and re-enqueue.
6. **Report** to the user what was restored and what has to be rerun.

### Patrol

All of these are session-only: they die with the coordinator session, so recreate them after every
restart or context reset.

- **Inbox Monitor.** Re-arm it whenever it expires.
  ```sh
  f=$COORD_DIR/inbox.log; n=$(wc -l < $f); while true; do m=$(wc -l < $f); if [ "$m" -gt "$n" ]; then tail -n +$((n+1)) $f | head -n $((m-n)) | awk '{print substr($0,1,600); fflush()}'; n=$m; elif [ "$m" -lt "$n" ]; then echo "INBOX SHRANK $n -> $m"; n=$m; fi; sleep 2; done
  ```
  Remote workers report with `hc send` to the COORD terminal, so their lines arrive as session
  messages, not inbox lines.
- **Turn-end nudge Monitor** (`bin/watch-turn-end-nudge.sh`). When a pi worker's turn ends without an
  inbox line in the last 5 minutes, it nudges the worker to continue. It reports to COORD only when
  the worker had just notified, or after 3 nudges in a row.
- **Watched-PID Monitor** (`bin/watch-pids.sh`). Emits one line when a PID in `watch-pids.txt` ends,
  for example the batch assembler's static checks.
- **Disk guard Monitor** (`bin/disk-guard.sh`). Emits a line when btrfs unallocated space or free space runs
  low. Then clean `target/` directories that have been idle for more than 12 hours, and nothing else
  without the user's approval.
- **Patrol cron.** Runs every 15 minutes at off-minutes (e.g. `4,19,34,49 * * * *`). Each run:
  1. Handle every new inbox line (RRs, questions), then update `mark`. Re-arm any expired Monitor.
  2. Run `hc ls` and read each worker's pane, local and remote.
     - Answer open dialogs.
     - Look for stalls, errors, and rule violations.
     - A "Concurrency limit exceeded" or "No active subscription" error is a rate limit: send `/goal resume` again.
     - Give an idle worker its next task from `TODO.md` (a fresh session, see Assigning work), or tell the user.
  3. Kill workers that are idle with no open task, and record each one in the ledger.
  4. Check open PRs and GitHub Merge Queue runs (`gh pr list`, `gh run list --event merge_group`); fast-forward local `main` once a PR merges.

## Running in Cindy

These rules apply to workers in the Cindy team that COORD leads. COORD is the team lead; each worker is
a separate task that the user can open and read. The herdr section does not apply here: there is no
`hc send`, `notify.sh`, `inbox.log`, `mark`, turn-end nudge, `/goal`, `goal_wait` or `goal_complete`.

### Team

- COORD opens the team once with `start_team`. Workers cannot open teams of their own.
- **Worker limit.** The limit is set in the Cindy settings of the COORD machine, not of the machine the
  user is sitting at. The default is 8 and the maximum is 20. The `create_worker` receipt shows the
  limit and the free slots.
- Label workers `w<n>`, with the same number as in `TODO.md`. A label is free again after
  `archive_worker`.

| Action | Cindy tool |
|---|---|
| Launch one worker / several | `create_worker` / `create_workers` |
| List workers | `list_workers` |
| Send an answer, a verdict or the next step | `send_to_worker` (queued while the worker is busy) |
| Correct a worker in the middle of its turn | `send_to_worker` with `delivery=steer`; if the receipt says `queued`, the worker sees it only after the turn, and on another machine COORD cannot withdraw it |
| Replace the current task | `interrupt_worker` |
| Read a full report | `read_report` with the id from the notice |
| End a worker | `archive_worker` |

### Machines and models

- `get_workspace_info` lists the machines a worker can run on. Pass the id as `execution_device_id`. The
  machine must be signed in to the same Cindy account, be online, and allow remote control.
- Pi workers need Cindy running on that machine; a machine reached only through SSH cannot run them.
- The model provider can be on a third machine (`agent_device_id`). That machine must stay online for as
  long as the worker runs.
- Use `auto/deepseek-flash` from the `magpie` provider at effort `max`, as in herdr. All workers share its
  rate limit, so add workers in small groups and watch for rate-limit errors before adding more.
- A worker on another machine cannot read the COORD machine's files. Hand code over through a pushed
  branch. Sync briefs and other coordinator files before the launch; `hc exec` and `hc file` still do
  this copying, and remain the way to read a file there.

### Launching a worker

1. Create the worktree first, on the machine where the worker will run, with the links and fixtures
   from the Slice workflow. Do not use Cindy's `new_worktree`: it leaves out the `OrcaSlicer` and
   `target/resources` links, and archiving the worker recycles the worktree.
2. Call `create_worker` with that worktree as `working_dir`, and with the agent, model, provider and
   effort stated explicitly.
3. Write `initial_task` so that it stands alone: the worker's name, the goal, the brief's absolute path on
   the worker's machine, the branch and base, the CPU group, the limits, and what to deliver.
4. The receipt's `initial_task_state` can be `queued`. Check once that the worker has started, then
   wait for its report.

Tools may be missing from `PATH` in a Cindy session. Run `cargo`, `bun`, `git commit` and `git push`
through `direnv exec .`, on the COORD machine too. Cindy can add an untracked `.claude/` directory to a
worktree, so stage files by name and never use `git add -A`.

### Reporting

- The final message of a worker's turn reaches COORD automatically. It contains the status
  (REVIEW-REQUEST, BLOCKED or DONE), branch, base, tip, commits, results per lane with counts, statics,
  the report path, and everything that was not run.
- A worker ends its turn when the step it was given is finished, or when only COORD can decide how to go
  on. It does not end a turn to report progress, and does not keep one open to wait for an answer.
  COORD's reply starts its next turn.
- Report files still go to `$COORD_DIR/inbox/` on the worker's machine.
- COORD does not poll workers. `worker_status` and `read_worker` are only for a worker that seems stuck.

### Recovery after a crash or reboot

1. Reopen the COORD task in Cindy and call `get_workspace_info` to see which workers are left.
2. Continue a worker that stopped with an error with `send_to_worker`; it keeps its context. For a
   rate limit, wait or change the model first. `set_worker_runtime` changes the model of a worker on
   the COORD machine, but not of one on another machine.
3. Relaunch a worker that is gone from its brief and worktree, as a fresh session.
4. Do the lost-state checks and the report to the user (steps 5 and 6 of the herdr recovery).

### Patrol

The patrol is a Cindy schedule bound to the COORD task (`schedule_create` with
`bindToCurrentSession=true`), so it survives a restart. It runs every hour, because worker reports arrive
without it. Each run:

1. Check that no worker is stopped by an error or waiting for an answer.
2. Check open PRs and Merge Queue runs, and fast-forward local `main` after a merge.
3. Check free disk space on each machine in use. The cleaning rule is the same as in herdr.
4. Archive workers whose task is accepted, and give free slots to the next tasks in `TODO.md`.

## Assigning work

- Every slice is a source-cited rewrite of an upstream `libslic3r` / `libvgcode` boundary (see
  `AGENTS.md`).
- Before dispatching:
  - Verify the premise against `main`.
  - Dedupe: grep open PRs, origin branches, and the ledger for the same upstream lines.
- Every task gets a brief in `$COORD_DIR/briefs/`, written in three parts:
  1. A header naming the worker, the TODO item, and the worker's CPU group.
  2. The common block, which is the same for all briefs:
     - read this file and `AGENTS.md`;
     - the standing rules in short form;
     - the upstream source checkout and the base;
     - how to report.
     - For a remote machine, a machine block comes first. It covers the dev shell, worktree setup,
       the lane recipe, and how to report from there.
  3. The task, which runs in two steps:
     1. **Premise, with no commits.** Reproduce the issue in both lanes, cite the upstream lines and the
        Ares boundary, measure sibling inputs, dedupe, and propose RRs. Then send a REVIEW-REQUEST and wait.
     2. **After COORD's GO,** the RRs as accepted.

     The lead names the upstream files, functions and lines, the measured witness, and the evidence
     path. Write the included and deferred behaviour explicitly.
- Record the assignment on the `TODO.md` line: worker, time, and brief.
- Give each worker a disjoint CPU group (see Machines) and, for browser tests, its own preview port.
  Exploration-only workers (investigation, no test suites or full builds) get no dedicated CPUs and
  run unpinned.
- Launch a fresh session for each task: [in herdr](#running-in-herdr) or [in Cindy](#running-in-cindy).
- **Premise verdicts.** Accept a premise with a GO that names the RRs, the base, and any scope changes.
  File newly found gaps as new `TODO.md` items rather than widening the RR.

## Slice workflow (worker side)

1. Create a new worktree under `$WORKTREES` from the base COORD names (`main` or an agreed
   predecessor), on the worker's own branch.
   - Link `OrcaSlicer` in the worktree root to the pinned upstream checkout; local probes read it there.
   - With Python 3.12 available, run `bash scripts/gen-fixtures` from the new worktree root before
     `cargo build`, `cargo clippy --all-targets`, or `cargo nextest`.
   - Give each worktree its own `CARGO_TARGET_DIR`, so concurrent builds do not lock or overwrite each other.
   - Ensure local `hk` git hooks (`hk.pkl`) are active (`hk install` in the repository); web hooks and CI use the pinned Bun canary from `.github/actions/setup-bun`, and a Bun without native lint fails the lint steps.
   - Link `target/resources` to the upstream `resources` directory for parity targets; without it,
     shared parity cases fail on their group header lines.
   - On a machine without the tools on `PATH`, use the repository dev shell (see Machines).
2. Commit in TDD order:
   1. the spec in `docs/architecture/`;
   2. a failing test (RED);
   3. the fix (GREEN).

   The upstream reference is the pinned Orca release (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
3. Run focused local checks before pushing:
   - affected parity cases in both modes (official and seeded), using each mode's canonical
     environment, reference flags, Moonraker env, shared `ARES_ORCA_CACHE_DIR`, and `pin-runner.sh`
     affinity;
   - before focused verification, verify the worktree's `OrcaSlicer` link points to the pinned
     revision; disclose any failed preflight as not executed rather than PASS/FAIL;
   - `cargo fmt --check`;
   - `cargo clippy --workspace --all-targets -- -D warnings`;
   - `cargo check --target wasm32-unknown-unknown -p ares-core -p ares-wasm`;
   - web static checks (`bun run --cwd web fmt:check`, `bun --cwd web lint --no-script --max-warnings=0 packages app e2e pages`, `typecheck`, `test:unit`) and
     focused Playwright specs when web or WASM code is touched.
4. Push the branch to `origin` (local `hk` `pre-push` hook runs in `< 9s`). Send a REVIEW-REQUEST
   as described for [herdr](#running-in-herdr) or [Cindy](#running-in-cindy), with branch, tip, base, commits,
   verification results, and RR file path, then wait for COORD review.
   - Re-check the RR against the current batch branch with
     `git merge-tree --write-tree --name-only --merge-base=<your base> <batch tip> <your tip>`
     and report the result.
   - Workers run only focused checks and statics. The whole suite runs in CI (see Merging).

   Before sending it, check every item:

   - every commit and SHA named exists locally and the branch tip is on `origin`;
   - every reported number is copied from a log that exists under the evidence directory, named
     next to the number; a run that did not execute is reported as not executed, never as a result;
   - failing-first ran on the exact test commit with `--no-fail-fast` in both lanes, and the code
     commit touches no test files (`/tests/`, `/e2e/`, `*.spec.ts`);
   - every changed `.rs`/`.ts`/`.tsx` file is at most 400 lines at every commit;
   - when a `web/packages` module is added or renamed, `web/e2e/package.spec.ts` has been run and
     `PACKED_FILES` in it lists only real public exports;
   - `cargo fmt --check`, native Clippy and wasm32 Clippy pass at the tip. Both Clippy runs use
     `--all-targets`.
   - MSVC Clippy passes at the tip for all `ares-cli` targets, including tests. Run
     `cargo clippy --locked -p ares-cli --all-targets --target x86_64-pc-windows-msvc -- -D warnings`.
   - the diff and every commit message are free of internal labels and local paths, carry no
     `Co-Authored-By:` trailer, add no allow or expect attributes, and leave the frozen
     `orca_parity.rs` root unchanged.

## Review (COORD)

For each RR, check:
- **History.** The three-dot diff `git diff main...tip`, every commit message, and base ancestry
  (`git merge-base --is-ancestor main tip`, or the agreed predecessor).
- **Author and trailers.** Author/committer is `5aaee9 <7685264+5aaee9@users.noreply.github.com>`.
  Commit messages MUST NOT contain any `Co-Authored-By:` trailer.
- **Hygiene.** Grep commit messages and diff (docs included). Flag any of:
  - `Co-Authored-By:` trailers;
  - worker and batch labels, COORD, coordinator;
  - RR, RED, GREEN, FULL, STOP, gate, queued;
  - approved, review, pending, frozen, qualify/qualification, integrated, evidence;
  - CPU numbers, local paths;
  - `#[allow]` / `#[expect]`.
- **Code.** Compare against cited upstream lines. Reject comparator weakening, masks, fitted
  expectations, committed Native goldens, assertions that Ares differs from Native, and
  non-generated files over 400 lines.
- **Clippy & static.** Verify `--all-targets` Clippy, wasm32 check, and web static checks.
- **Test-file discipline.** A commit that is neither a test commit nor a docs commit must not
  touch test files (`/tests/`, `/e2e/`, `*.spec.ts`); the audit fails any such commit.
- **Per-commit audit.** Run `bin/rr-audit.sh` over the range. It greps every commit message and
  every added line, checks the LOC of each changed file at every commit, and checks base ancestry.
- **Applies cleanly.** Run `git merge-tree --write-tree --name-only --merge-base=<range base> <batch tip> <range tip>`
  against the current batch branch. Always pass the range base explicitly, so ranges whose base is an
  earlier pre-rebase tip are measured correctly.

Record the verdict in the ledger and the `TODO.md` line. Then append the accepted range
(`<base>..<tip>`, source branch, merge-tree result) to the batch assembler's brief and message the
assembler (see Batch / release PRs).

## Merging via GitHub Merge Queue

`main` is protected by a GitHub Ruleset requiring linear history, a Pull Request, and **GitHub
Merge Queue** with the two required status checks `tier1-gate` and `pages-build`. Direct pushes to
`main` are disabled. Full CI architecture, latency budgets, shard completeness proofs, and GHCR
oracle image details live in [docs/ci-merge-queue.md](ci-merge-queue.md).

### Standard PR flow (single accepted chain)

1. **Prepare clean PR commits.** On top of `origin/main`, produce one clean linear commit per
   logical slice (squashing worker TDD iterations when appropriate via `git commit-tree` or rebase,
   preserving exact verified tree, `5aaee9` author/committer, no `Co-Authored-By:` trailer, and
   clean message with zero internal labels). Push the PR branch and open a PR targeting `main`
   (`gh pr create --base main`).
2. **PR fast loop (`pull_request`, ~30–60s).** `Tier 1` runs `fast-checks` (merged `cargo fmt`,
   `bun fmt`, `bun lint`, TS7 `bun check`, `bun test --randomize`, shard proofs with strict ms
   budgets) in parallel with diff-selected `rust-wasm-check`, `rust-clippy`, and `rust-nonparity`
   (`scripts/ci/select-pr-checks.sh`), while `Cloudflare Pages` runs `pages-build`.
   - When an on-demand full parity check is desired before queuing, add the `run-full-parity`
     label to the PR.
3. **Enqueue into Merge Queue.** Once review is complete and PR checks pass, arm Merge Queue:
   ```sh
   gh pr merge <pr-number> --auto --rebase
   ```
   GitHub rebases the PR onto the latest `main` in a speculative `merge_group` ref.
4. **Complete Merge Queue gate (`merge_group`).**
   - **Docs-only fast path (strictly fail-closed):** When every changed file in
     `merge_group.base_sha..HEAD` is a pure Markdown doc (`docs/**/*.md`, `README.md`, `AGENTS.md`,
     `CONTRIBUTING.md`, `CHANGELOG.md`; never `THIRD_PARTY_NOTICES.md` or any code/CI/config file),
     `merge-scope` skips the 25-minute parity/web E2E matrix and completes in ~40 seconds via
     `fast-checks`, `tier1-gate`, and `pages-build`.
   - **All other changes (100% complete suite):** Any non-doc file or unreadable/empty diff fails
     closed to the complete 29-job suite on public `ubuntu-latest` runners:
     - `fast-checks`, `rust-wasm-check`, `rust-clippy`, `rust-nonparity`;
     - `build-parity` (builds `orca_parity` nextest archive + `target/debug/ares` and proves 100%
       8-shard completeness for both official and seeded profiles);
     - 8 `parity-official` shards + 8 `parity-seeded` shards using the pinned, SHA-256-verified GHCR
       `ci-oracles` v2.5.0 image (zero Nix installation) and SHA-verified Moonraker extractors;
     - `web-build` (release CLI, `gen-configdef --check`, `verify-configdef.mjs`, WASM + web app +
       unit tests + desktop shard completeness proof);
     - `web-streaming`, 4 timing-balanced `web-desktop` shards, and `web-packages-mobile`
       (reusing the prebuilt `orca_parity` archive, `--workers 1 --retries 0`);
     - `tier1-gate` and `Cloudflare Pages` (`pages-build`).
5. **Auto-merge & production deploy.** When `tier1-gate` and `pages-build` both pass 100% green,
   GitHub Merge Queue fast-forwards `main` with linear history. On `push: main`, `Tier 1` does not
   re-run tests already gated by `merge_group`; `Cloudflare Pages` only builds/packages
   `web/app/dist` and deploys directly to production.
6. **Handling Merge Queue failures.**
   - Never retry flaky jobs, relax budgets/timeouts, skip tests, or weaken comparators.
   - GitHub cancels `rust-cli-macos-check` when no macOS runner is free ("The job was not acquired by
     Runner"). No check has run then, so this is not a flaky job: `rust-cli-macos-retry` asks once
     more in the same run, for an Intel Mac, because GitHub keeps those in a separate pool. If that is
     cancelled too, and nothing else failed, enqueue the PR again unchanged. Other failures follow the
     rules below.
   - Inspect failing job logs (`gh run view <run-id> --log-failed` or
     `gh api --allow-escape-sequences repos/ProjectPandar/ares/actions/jobs/<job-id>/logs`).
   - Fix the root cause cleanly on the PR branch. While a PR is still active in the Merge Queue,
     branch pushes are blocked (`GH006`); dequeue first via GraphQL `dequeuePullRequest` if needed,
     push the fix, and re-arm `gh pr merge <pr-number> --auto --rebase`.
7. **Post-merge sync.** After Merge Queue lands a PR:
   - Fast-forward local `main`: `git fetch origin && git pull --ff-only origin main`.
   - Remove finished PR worktrees (`git worktree remove`) and rebase active worker branches onto
     updated `origin/main` (`git rebase origin/main`).

### Batch / release PRs (`chore: release 0.1.<N>`)

When multiple accepted chains should land together as a versioned batch/release (or share
dependencies):

1. **Assembly, range by range.** The batch assembler keeps one batch branch. For each accepted range COORD appends to its brief, it does the following:
   - Cherry-pick the range exactly, in order. Keep authorship and messages; no squash, and no hand
     conflict resolution without COORD.
   - Check `git range-diff` (every commit `=`).
   - Run the statics on the new tip in the background:
     - `cargo fmt --check`;
     - workspace and wasm32 Clippy with `--all-targets -D warnings`;
     - the wasm32 check;
     - the MSVC leg;
     - web `fmt:check`, `lint`, `typecheck` and `test:unit`.
   - Report the new tip and the statics PID. COORD adds the PID to `watch-pids.txt`.
   - When the run ends, COORD verifies both status files (every step `rc=0`, `EXIT=0`) and sends a GO.
     The assembler pushes the batch branch only after that GO.
   - A file that a range pushes over 400 lines gets a pure-move split commit from the assembler
     before the next range.
2. **Closing the batch.** COORD closes the batch when it is large enough. The assembler then builds
   the landing branch on `origin/main`:
   - one squash commit per accepted chain, in batch order, with a clean message and `5aaee9` as author and committer;
   - the release commit `chore: release 0.1.<N>` last. It updates:
     - `[workspace.package].version` in root `Cargo.toml`;
     - `version` in `web/app/package.json` (and `web/bun.lock` if updated);
     - `Cargo.lock` via `cargo update -w --offline`.

   The tree of the last squash commit must equal the batch tip's tree. The assembler pushes the
   landing branch and sends a REVIEW-REQUEST. New accepted ranges meanwhile go to the next batch,
   stacked on the closed batch tip.
3. **Review and PR.** COORD checks the tree equality and audits the complete PR commit range:
   authors, zero `Co-Authored-By:` trailers, hygiene, LOC `<= 400`. COORD then opens the release PR
   targeting `main`, and waits for the tree-addressed web-build producer check on the PR head to be
   green before enqueueing it via `gh pr merge <pr> --auto --rebase`. An in-progress producer is not
   sufficient; this ordering rule does not change repository rulesets or required checks.
4. **Merge Queue.** GitHub Merge Queue runs the full 29-job suite and lands the release atomically onto `main`.
   This suite is the only qualification gate: workers run review-level checks (fmt, clippy,
   focused tests) and do not run local FULL, pre-full or web-full qualification. Local machine runs
   (`$COORD_DIR/bin/batch/` against local Nix oracles) are only for profiling or bisecting a failure.
   After the merge, the next batch is rebased onto `origin/main` without any tree change.

### Oracle and toolchain image updates

- Updating pinned OrcaSlicer v2.5.0 oracle patches/recipes triggers `.github/workflows/oracles-build.yml`
  on `main`, publishing a new content-addressed `ghcr.io/projectpandar/ares/ci-oracles:<tag>`
  digest and pruning stale tags. Update `ORACLE_IMAGE_DIGEST` in `scripts/ci/oracle-image.env`
  via a normal PR once published.
- Updating runner toolchain pins triggers `.github/workflows/toolchain-build.yml` on `main`.

## Standing rules

- **Git.**
  - Never push directly to `main` and never force-push `main`. `--force-with-lease` only on a
    worker's own branch or the batch landing branch.
  - Never `--no-verify` and never bypass `hk` hooks or Merge Queue required checks.
  - Never use `git stash`: all worktrees share one stash, so a stash can be popped or dropped by
    another checkout. Commit work in progress on your own branch or copy the files aside instead.
  - Never include `Co-Authored-By:` trailers in commit messages.
  - Don't amend accepted commits without asking.
  - Never `rm -rf` a variable path.
- **Secrets.**
  - Never read or print tokens or credentials.
  - Never commit user-supplied files or anything derived from them; use synthetic fixtures.
- **Tests.**
  - Public-API E2E with meaningful behaviour names.
  - No committed Native outputs.
  - Output must not depend on core count.
  - Upstream undefined behaviour is not ported. When a UB mechanism yields a stable result that is
    measured identical in both Native lanes (for example a deterministic library exception), port that
    result, never the mechanism, and record it in an ARD. Results that depend on garbage values or the
    platform stay unported. Flag every new UB case to the user.
  - Load canonical reference flags for every local parity run; skipped required Native comparisons
    never count as PASS.
  - Zero test retries, zero relaxed budgets/timeouts, zero change-detector tests (see `AGENTS.md`).
- **Native instrumentation.** Use only `printf` instrumentation compiled into a local upstream build.
  Do not use a debugger or debugger scripts.
- **Approval.** Destructive or outward-facing actions need the user's approval.
- **Reporting.** Report to the user briefly, in Chinese.
