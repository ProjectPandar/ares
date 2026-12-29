import { expect, test } from "bun:test";
import { formatBedFilamentMessage } from "../app/src/state/bedFilament.ts";
import { LiveValidationScheduler } from "../app/src/state/liveValidation.ts";

function fakeTimers() {
  let next = 1;
  const timers = new Map();
  return {
    timers,
    setTimeout(callback, delayMs) {
      const handle = next++;
      timers.set(handle, { callback, delayMs });
      return handle;
    },
    clearTimeout(handle) {
      timers.delete(handle);
    },
    runNext() {
      const entry = timers.entries().next().value;
      if (!entry) throw new Error("no timer is scheduled");
      const [handle, timer] = entry;
      timers.delete(handle);
      timer.callback();
    },
  };
}

function fakeIdle() {
  const listeners = new Set();
  return {
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    notify() {
      for (const listener of [...listeners]) listener();
    },
  };
}

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

function makeScheduler(overrides = {}) {
  const timers = fakeTimers();
  const idle = fakeIdle();
  const state = { canRun: true, busy: false, ...overrides };
  const scheduler = new LiveValidationScheduler({
    delayMs: 200,
    canRun: () => state.canRun,
    isBusy: () => state.busy,
    subscribeIdle: (listener) => idle.subscribe(listener),
    timers,
  });
  return { scheduler, timers, idle, state };
}

test("debounces edits, checks only the newest signature and skips an unchanged signature", async () => {
  const { scheduler, timers } = makeScheduler();
  const calls = [];
  const results = [];
  const update = (tag) =>
    scheduler.update({
      active: true,
      signature: [tag],
      run: async () => {
        calls.push(tag);
        return tag;
      },
      onResult: (result) => results.push(result),
    });

  update("first");
  expect(timers.timers.size).toBe(1);
  update("second");
  expect(timers.timers.size).toBe(1);
  timers.runNext();
  await flush();
  expect(calls).toEqual(["second"]);
  expect(results).toEqual(["second"]);

  update("second");
  expect(timers.timers.size).toBe(0);
  await flush();
  expect(calls).toEqual(["second"]);
  expect(results).toEqual(["second"]);
});

test("waits while another worker call is pending and retries on idle", async () => {
  const { scheduler, timers, idle, state } = makeScheduler();
  const calls = [];
  const results = [];
  state.busy = true;
  scheduler.update({
    active: true,
    signature: [1],
    run: async () => {
      calls.push(1);
      return "busy-result";
    },
    onResult: (result) => results.push(result),
  });
  timers.runNext();
  await flush();
  expect(calls).toEqual([]);
  expect(timers.timers.size).toBe(0);

  state.busy = false;
  idle.notify();
  await flush();
  expect(calls).toEqual([1]);
  expect(results).toEqual(["busy-result"]);
});

test("does nothing while a slice blocks validation and runs the same signature when allowed again", async () => {
  const { scheduler, timers, state } = makeScheduler({ canRun: false });
  const calls = [];
  const results = [];
  const input = {
    active: true,
    signature: ["slice"],
    run: async () => {
      calls.push("slice");
      return "done";
    },
    onResult: (result) => results.push(result),
  };
  scheduler.update(input);
  timers.runNext();
  await flush();
  expect(calls).toEqual([]);

  state.canRun = true;
  scheduler.update(input);
  expect(timers.timers.size).toBe(1);
  timers.runNext();
  await flush();
  expect(calls).toEqual(["slice"]);
  expect(results).toEqual(["done"]);
});

test("drops a stale in-flight result and schedules only the newest state", async () => {
  const { scheduler, timers } = makeScheduler();
  const calls = [];
  const results = [];
  const old = deferred();
  const fresh = deferred();
  scheduler.update({
    active: true,
    signature: ["old"],
    run: async () => {
      calls.push("old");
      return old.promise;
    },
    onResult: (result) => results.push(result),
  });
  timers.runNext();
  expect(calls).toEqual(["old"]);

  scheduler.update({
    active: true,
    signature: ["new"],
    run: async () => {
      calls.push("new");
      return fresh.promise;
    },
    onResult: (result) => results.push(result),
  });
  expect(timers.timers.size).toBe(0);
  old.resolve("stale");
  await flush();
  expect(results).toEqual([]);
  expect(timers.timers.size).toBe(1);
  timers.runNext();
  expect(calls).toEqual(["old", "new"]);
  fresh.resolve("fresh");
  await flush();
  expect(results).toEqual(["fresh"]);
});

test("empty or inactive state clears notices without running validation", async () => {
  const { scheduler, timers } = makeScheduler();
  let cleared = 0;
  let calls = 0;
  scheduler.update({
    active: false,
    signature: ["empty"],
    run: async () => {
      calls += 1;
      return "unused";
    },
    onResult: () => {},
    onClear: () => (cleared += 1),
  });
  expect(timers.timers.size).toBe(0);
  expect(calls).toBe(0);
  expect(cleared).toBe(1);

  scheduler.update({
    active: true,
    signature: ["ready"],
    run: async () => {
      calls += 1;
      return "ready";
    },
    onResult: () => {},
  });
  scheduler.update({
    active: false,
    signature: ["empty-again"],
    run: async () => "unused",
    onResult: () => {},
    onClear: () => (cleared += 1),
  });
  expect(timers.timers.size).toBe(0);
  expect(calls).toBe(0);
  expect(cleared).toBe(2);
});

test("bed/filament mismatch builds the window text from the core parameters", () => {
  expect(
    formatBedFilamentMessage(
      { plate: 1, bed: "High Temp Plate", filament: 2, warning: false },
      "Bambu PLA Basic @BBL X2D 0.4 nozzle",
    ),
  ).toBe(
    "Plate 1: High Temp Plate is not suggested for use printing filament 2 (Bambu PLA Basic). If you still want to do this print job, please set this filament's bed temperature to a number that is not zero.\n",
  );
  expect(
    formatBedFilamentMessage(
      { plate: 2, bed: "Textured PEI Plate", filament: 1, warning: true },
      "Bambu PLA Matte @BBL A1M",
    ),
  ).toBe(
    "Plate 2: filament 1 (Bambu PLA Matte) has a bed temperature of 0 on the Textured PEI Plate. Filament presets use 0 for plates that do not suit the filament; if you did not set it on purpose, choose another plate.\n",
  );
  // An explicit alias (no @ suffix) is kept as the display name.
  expect(
    formatBedFilamentMessage({ plate: 1, bed: "Cool Plate", filament: 1, warning: true }, "My custom filament"),
  ).toContain("filament 1 (My custom filament)");
});
