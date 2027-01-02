import { expect, test } from "bun:test";
import { NotificationCenter, defaultDurationMs, normalizedNotificationText } from "../app/src/notifications/center.ts";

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
    run(handle) {
      const timer = timers.get(handle);
      if (!timer) throw new Error(`timer ${handle} is not scheduled`);
      timers.delete(handle);
      timer.callback();
    },
  };
}

const input = (overrides) => ({
  type: "notice",
  level: "warning",
  text: "message",
  ...overrides,
});

test("default fade times and ordering follow NotificationManager", () => {
  expect(defaultDurationMs("error")).toBe(0);
  expect(defaultDurationMs("warning")).toBe(0);
  expect(defaultDurationMs("important")).toBe(20_000);
  expect(defaultDurationMs("progress")).toBe(2_000);
  expect(defaultDurationMs("print-info-short")).toBe(5_000);
  expect(defaultDurationMs("regular")).toBe(10_000);
  expect(defaultDurationMs("print-info")).toBe(10_000);
  expect(defaultDurationMs("hint")).toBe(300_000);
  expect(defaultDurationMs("serious")).toBe(10_000);
  expect(normalizedNotificationText(" a \n\tb ")).toBe("ab");
});

test("publish replaces one notification per type and keeps level order stable", () => {
  const center = new NotificationCenter(fakeTimers());
  const regular = center.publish(input({ type: "regular", level: "regular", text: "regular one" }));
  const warning = center.publish(input({ type: "warning", level: "warning", text: "warning one" }));
  const error = center.publish(input({ type: "error", level: "error", text: "error one" }));
  expect(center.getSnapshot().map((notice) => notice.id)).toEqual([regular, warning, error]);

  const replaced = center.publish(input({ type: "warning", level: "warning", text: "warning two" }));
  expect(replaced).toBe(warning);
  expect(center.getSnapshot().map((notice) => notice.text)).toEqual(["regular one", "warning two", "error one"]);
  expect(center.getSnapshot().find((notice) => notice.id === replaced).text).toBe("warning two");

  const secondRegular = center.publish(input({ type: "regular", level: "regular", text: "regular two" }));
  expect(secondRegular).toBe(regular);
  expect(center.getSnapshot().map((notice) => notice.text)).toEqual(["regular two", "warning two", "error one"]);
});

test("stacked notifications match whitespace-normalized text; append joins a group", () => {
  const center = new NotificationCenter(fakeTimers());
  const first = center.publish(input({ type: "stack", stack: true, text: "alpha" }));
  const second = center.publish(input({ type: "stack", stack: true, text: "beta" }));
  expect(first).not.toBe(second);
  expect(center.getSnapshot()).toHaveLength(2);

  const same = center.publish(input({ type: "stack", stack: true, text: " a l p h a " }));
  expect(same).toBe(first);
  expect(center.getSnapshot()).toHaveLength(2);
  expect(center.getSnapshot().find((notice) => notice.id === first).text).toBe(" a l p h a ");

  const appended = center.publish(input({ type: "group", append: true, group: "support", text: "one" }));
  expect(center.publish(input({ type: "group", append: true, group: "support", text: "two" }))).toBe(appended);
  expect(center.getSnapshot().find((notice) => notice.id === appended).text).toBe("one\ntwo");
  const other = center.publish(input({ type: "group", append: true, group: "gap", text: "three" }));
  expect(other).not.toBe(appended);
  expect(center.getSnapshot()).toHaveLength(4);
});

test("fade timer removes a notice, and update or close clears the old timer", () => {
  const timers = fakeTimers();
  const center = new NotificationCenter(timers);
  const id = center.publish(input({ level: "regular", text: "fades", durationMs: 500 }));
  expect(timers.timers.size).toBe(1);
  expect([...timers.timers.values()][0].delayMs).toBe(500);
  const firstTimer = [...timers.timers.keys()][0];

  const updated = center.publish(input({ level: "regular", text: "fades later", durationMs: 500 }));
  expect(updated).toBe(id);
  expect(timers.timers.has(firstTimer)).toBe(false);
  const secondTimer = [...timers.timers.keys()][0];
  timers.run(secondTimer);
  expect(center.getSnapshot()).toEqual([]);

  const persistent = center.publish(input({ level: "warning", text: "stays" }));
  expect(timers.timers.size).toBe(0);
  center.close(persistent);
  expect(center.getSnapshot()).toEqual([]);
});

test("a faded notice dismisses its source and does not return when another notice is added", () => {
  const timers = fakeTimers();
  const center = new NotificationCenter(timers);
  let source = [{ key: "first", text: "first tower" }];
  const sync = () =>
    center.syncSource(
      "tower-notices",
      source.map((item) =>
        input({
          type: "wipe-tower-notice",
          key: item.key,
          level: "regular",
          text: item.text,
          durationMs: 500,
          onClose: () => {
            source = source.filter((candidate) => candidate.key !== item.key);
          },
        }),
      ),
    );

  sync();
  expect(center.getSnapshot().map((notice) => notice.text)).toEqual(["first tower"]);
  expect(timers.timers.size).toBe(1);
  timers.run([...timers.timers.keys()][0]);
  expect(source).toEqual([]);
  expect(center.getSnapshot()).toEqual([]);

  source.push({ key: "second", text: "second tower" });
  sync();
  expect(center.getSnapshot().map((notice) => notice.text)).toEqual(["second tower"]);
});

test("pointer hover clears a notice timer and leaving starts the full time again", () => {
  const timers = fakeTimers();
  const center = new NotificationCenter(timers);
  const id = center.publish(input({ type: "hover", level: "regular", text: "pauses", durationMs: 500 }));
  expect(timers.timers.size).toBe(1);
  center.pauseFade(id);
  expect(timers.timers.size).toBe(0);
  expect(center.getSnapshot()).toHaveLength(1);
  center.resumeFade(id);
  expect(timers.timers.size).toBe(1);
  expect([...timers.timers.values()][0].delayMs).toBe(500);
  timers.run([...timers.timers.keys()][0]);
  expect(center.getSnapshot()).toEqual([]);
});

test("dismiss calls onClose, while programmatic close, closeType and clear only remove", () => {
  const timers = fakeTimers();
  const center = new NotificationCenter(timers);
  let closed = 0;
  const first = center.publish(input({ type: "a", text: "first", onClose: () => (closed += 1) }));
  const second = center.publish(input({ type: "b", text: "second" }));
  expect(center.dismiss(first)).toBe(true);
  expect(closed).toBe(1);
  expect(center.getSnapshot().map((notice) => notice.id)).toEqual([second]);
  expect(center.close(first)).toBe(false);

  const third = center.publish(input({ type: "a", text: "third" }));
  expect(center.closeType("a")).toBe(1);
  expect(center.getSnapshot().map((notice) => notice.id)).toEqual([second]);
  center.clear();
  expect(center.getSnapshot()).toEqual([]);
  expect(timers.timers.size).toBe(0);
  expect(third).not.toBe(second);
});

test("syncSource updates stable keys, removes missing keys and leaves other sources alone", () => {
  const center = new NotificationCenter(fakeTimers());
  const direct = center.publish(input({ type: "direct", text: "stay" }));
  center.syncSource("one", [
    input({ type: "derived", key: "a", text: "A" }),
    input({ type: "derived", key: "b", text: "B" }),
  ]);
  center.syncSource("two", [input({ type: "other", key: "x", text: "X" })]);
  const before = center.getSnapshot();
  const directBefore = before.find((notice) => notice.type === "direct");
  const aBefore = before.find((notice) => notice.text === "A");
  expect(directBefore.id).toBe(direct);

  center.syncSource("one", [
    input({ type: "derived", key: "a", text: "A2" }),
    input({ type: "derived", key: "c", text: "C" }),
  ]);
  const after = center.getSnapshot();
  expect(after.find((notice) => notice.text === "A2").id).toBe(aBefore.id);
  expect(after.some((notice) => notice.text === "B")).toBe(false);
  expect(after.filter((notice) => notice.source === "two")).toHaveLength(1);
  expect(after.find((notice) => notice.id === direct)).toBeDefined();
  expect(after.map((notice) => notice.level)).toEqual(["warning", "warning", "warning", "warning"]);
  center.syncSource("one", []);
  expect(center.getSnapshot().some((notice) => notice.text === "A2" || notice.text === "C")).toBe(false);
});

test("sources synchronize into the one stack ordered by level", () => {
  const center = new NotificationCenter(fakeTimers());
  center.syncSource("export-notice", [
    input({ type: "export-notice", key: "export", level: "warning", text: "export" }),
  ]);
  center.syncSource("tool-error", [input({ type: "tool-error", key: "tool-error", level: "error", text: "tool" })]);
  center.syncSource("simplify", [
    input({ type: "simplify-suggestion", key: "s1", level: "regular", text: "simplify" }),
  ]);
  expect(center.getSnapshot().map((notice) => notice.text)).toEqual(["simplify", "export", "tool"]);
});
