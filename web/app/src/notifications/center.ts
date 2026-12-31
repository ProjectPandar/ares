/**
 * Notification host state, following NotificationManager's level, fade, matching and
 * ordering rules (`NotificationManager.cpp:3282-3328`, `NotificationManager.hpp:1048-1062`).
 */

export type NotificationLevel =
  "progress" | "hint" | "regular" | "print-info" | "print-info-short" | "important" | "warning" | "serious" | "error";

export const NOTIFICATION_LEVEL_RANK: Record<NotificationLevel, number> = {
  progress: 1,
  hint: 2,
  regular: 3,
  "print-info": 4,
  "print-info-short": 5,
  important: 6,
  warning: 7,
  serious: 8,
  error: 9,
};

/** `NotificationManager::get_standard_duration` in milliseconds. */
const DEFAULT_DURATION_MS: Record<NotificationLevel, number> = {
  progress: 2_000,
  hint: 300_000,
  regular: 10_000,
  "print-info": 10_000,
  "print-info-short": 5_000,
  important: 20_000,
  warning: 0,
  serious: 10_000,
  error: 0,
};

export const defaultDurationMs = (level: NotificationLevel): number => DEFAULT_DURATION_MS[level];

/** `PopNotification::compare_text`: compare without any whitespace. */
export function normalizedNotificationText(text: string): string {
  return text.replace(/\s+/g, "");
}

export interface NotificationLink {
  label: string;
  testId?: string;
  onClick: () => void;
}

export interface NotificationInput {
  /** Notification type; single notifications replace one another by this type. */
  type: string;
  /** Stable key within a source when using `syncSource`. */
  key?: string;
  level: NotificationLevel;
  text: string;
  durationMs?: number;
  link?: NotificationLink;
  closable?: boolean;
  role?: "status" | "alert";
  testId?: string;
  attrs?: Record<string, string | undefined>;
  /** Allow distinct texts of the same type; equal whitespace-normalized texts update. */
  stack?: boolean;
  /** Append to the matching type/group instead of replacing it. */
  append?: boolean;
  group?: string;
  /** Kept in the stack but not rendered (e.g. object info outside Prepare). */
  hidden?: boolean;
  onClose?: () => void;
}

export interface AppNotification extends Omit<NotificationInput, "key" | "durationMs"> {
  id: string;
  sequence: number;
  durationMs: number;
  closable: boolean;
  role: "status" | "alert";
  source?: string;
  sourceKey?: string;
}

type TimerHandle = ReturnType<typeof globalThis.setTimeout>;

export interface NotificationTimers {
  setTimeout(callback: () => void, delayMs: number): TimerHandle;
  clearTimeout(handle: TimerHandle): void;
}

const browserTimers: NotificationTimers = {
  setTimeout: (callback, delayMs) => globalThis.setTimeout(callback, delayMs),
  clearTimeout: (handle) => globalThis.clearTimeout(handle),
};

function defaultRole(level: NotificationLevel): "status" | "alert" {
  return level === "error" || level === "serious" || level === "warning" ? "alert" : "status";
}

export class NotificationCenter {
  private readonly items = new Map<string, AppNotification>();
  private readonly timers = new Map<string, TimerHandle>();
  private readonly listeners = new Set<() => void>();
  private snapshot: readonly AppNotification[] = Object.freeze([]);
  private nextId = 1;
  private nextSequence = 1;

  constructor(private readonly scheduler: NotificationTimers = browserTimers) {}

  readonly getSnapshot = (): readonly AppNotification[] => this.snapshot;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  private fields(input: NotificationInput): Omit<AppNotification, "id" | "sequence" | "source" | "sourceKey"> {
    return {
      type: input.type,
      level: input.level,
      text: input.text,
      durationMs: input.durationMs ?? defaultDurationMs(input.level),
      link: input.link,
      closable: input.closable ?? true,
      role: input.role ?? defaultRole(input.level),
      testId: input.testId,
      attrs: input.attrs,
      stack: input.stack,
      append: input.append,
      group: input.group,
      hidden: input.hidden,
      onClose: input.onClose,
    };
  }

  /** `push_notification_data` / `activate_existing`: match, replace or append, then push. */
  publish(input: NotificationInput): string {
    const match = this.findMatch(input);
    if (match) {
      const merged: AppNotification = input.append
        ? { ...match, text: `${match.text}\n${input.text}`, sequence: ++this.nextSequence }
        : { ...match, ...this.fields(input), sequence: ++this.nextSequence };
      this.items.set(match.id, merged);
      this.schedule(merged.id, merged.durationMs);
      this.rebuild();
      return match.id;
    }
    const id = `n${this.nextId++}`;
    const fields = this.fields(input);
    this.items.set(id, { id, sequence: ++this.nextSequence, ...fields });
    this.schedule(id, fields.durationMs);
    this.rebuild();
    return id;
  }

  /**
   * Reconciles all notifications owned by `sourceId` with a state-derived snapshot.
   * Existing keys keep their id and sequence; absent keys are closed. Other sources
   * and direct notifications are left untouched.
   */
  syncSource(sourceId: string, inputs: readonly NotificationInput[]): void {
    const desired = new Map<string, NotificationInput>();
    for (const input of inputs) {
      const key = input.key ?? (input.stack ? `${input.type}:${normalizedNotificationText(input.text)}` : input.type);
      desired.set(key, input);
    }
    for (const [id, existing] of [...this.items]) {
      if (existing.source === sourceId && !desired.has(existing.sourceKey ?? "")) {
        this.clearTimer(id);
        this.items.delete(id);
      }
    }
    for (const [sourceKey, input] of desired) {
      const existing = [...this.items.values()].find(
        (notice) => notice.source === sourceId && notice.sourceKey === sourceKey,
      );
      const fields = this.fields(input);
      if (existing) {
        const textChanged = existing.text !== fields.text;
        const durationChanged = existing.durationMs !== fields.durationMs;
        this.items.set(existing.id, { ...existing, ...fields });
        if (durationChanged || (fields.durationMs > 0 && textChanged)) this.schedule(existing.id, fields.durationMs);
      } else {
        const id = `n${this.nextId++}`;
        this.items.set(id, { id, sequence: ++this.nextSequence, source: sourceId, sourceKey, ...fields });
        this.schedule(id, fields.durationMs);
      }
    }
    this.rebuild();
  }

  /** Programmatic close: removes the notice without calling its `onClose` callback. */
  close(id: string): boolean {
    if (!this.items.delete(id)) return false;
    this.clearTimer(id);
    this.rebuild();
    return true;
  }

  /** User close button: runs the source callback, then removes the notice. */
  dismiss(id: string): boolean {
    const notice = this.items.get(id);
    if (!notice) return false;
    notice.onClose?.();
    return this.close(id);
  }

  closeType(type: string): number {
    let closed = 0;
    for (const [id, notice] of [...this.items]) {
      if (notice.type !== type) continue;
      this.clearTimer(id);
      this.items.delete(id);
      closed += 1;
    }
    if (closed > 0) this.rebuild();
    return closed;
  }

  clear(): void {
    for (const id of [...this.items.keys()]) this.clearTimer(id);
    this.items.clear();
    this.rebuild();
  }

  private findMatch(input: NotificationInput): AppNotification | undefined {
    for (const existing of this.items.values()) {
      if (existing.source !== undefined || existing.type !== input.type) continue;
      if (input.append) {
        if (existing.group === input.group) return existing;
        continue;
      }
      if (input.stack) {
        if (normalizedNotificationText(existing.text) === normalizedNotificationText(input.text)) return existing;
        continue;
      }
      return existing;
    }
    return undefined;
  }

  private schedule(id: string, durationMs: number): void {
    this.clearTimer(id);
    if (durationMs <= 0) return;
    const handle = this.scheduler.setTimeout(() => {
      this.timers.delete(id);
      this.dismiss(id);
    }, durationMs);
    this.timers.set(id, handle);
  }

  /** Pointer entering a card clears its fade timer (`NotificationManager.cpp:1117-1119`). */
  pauseFade(id: string): void {
    this.clearTimer(id);
  }

  /** Pointer leaving a card starts its full fade duration again. */
  resumeFade(id: string): void {
    const notice = this.items.get(id);
    if (!notice) return;
    this.schedule(id, notice.durationMs);
  }

  private clearTimer(id: string): void {
    const handle = this.timers.get(id);
    if (handle === undefined) return;
    this.timers.delete(id);
    this.scheduler.clearTimeout(handle);
  }

  private rebuild(): void {
    this.snapshot = Object.freeze(
      [...this.items.values()].sort(
        (left, right) =>
          NOTIFICATION_LEVEL_RANK[left.level] - NOTIFICATION_LEVEL_RANK[right.level] || left.sequence - right.sequence,
      ),
    );
    for (const listener of [...this.listeners]) listener();
  }
}

export const notifications = new NotificationCenter();
