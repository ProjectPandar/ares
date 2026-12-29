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
export function defaultDurationMs(level: NotificationLevel): number {
  switch (level) {
    case "error":
    case "warning":
      return 0;
    case "important":
      return 20_000;
    case "progress":
      return 2_000;
    case "print-info-short":
      return 5_000;
    case "regular":
    case "print-info":
      return 10_000;
    case "hint":
      return 300_000;
    default:
      return 10_000;
  }
}

/** `PopNotification::compare_text`: compare without any whitespace. */
export function normalizedNotificationText(text: string): string {
  return text.replace(/\s+/g, "");
}

export interface NotificationLink {
  label: string;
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

export interface NotificationTimers {
  setTimeout(callback: () => void, delayMs: number): number;
  clearTimeout(handle: number): void;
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
  private readonly timers = new Map<string, number>();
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

  /** `push_notification_data` / `activate_existing`: match, replace or append, then push. */
  publish(input: NotificationInput): string {
    const match = this.findMatch(input);
    if (match) {
      const merged: AppNotification = input.append
        ? { ...match, text: `${match.text}\n${input.text}`, sequence: ++this.nextSequence }
        : {
            ...match,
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
            onClose: input.onClose,
            sequence: ++this.nextSequence,
          };
      this.items.set(match.id, merged);
      this.schedule(merged.id, merged.durationMs);
      this.rebuild();
      return match.id;
    }
    const id = `n${this.nextId++}`;
    const durationMs = input.durationMs ?? defaultDurationMs(input.level);
    const notification: AppNotification = {
      id,
      sequence: ++this.nextSequence,
      type: input.type,
      level: input.level,
      text: input.text,
      durationMs,
      link: input.link,
      closable: input.closable ?? true,
      role: input.role ?? defaultRole(input.level),
      testId: input.testId,
      attrs: input.attrs,
      stack: input.stack,
      append: input.append,
      group: input.group,
      onClose: input.onClose,
    };
    this.items.set(id, notification);
    this.schedule(id, durationMs);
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
      const durationMs = input.durationMs ?? defaultDurationMs(input.level);
      if (existing) {
        const textChanged = existing.text !== input.text;
        const durationChanged = existing.durationMs !== durationMs;
        const updated: AppNotification = {
          ...existing,
          type: input.type,
          level: input.level,
          text: input.text,
          durationMs,
          link: input.link,
          closable: input.closable ?? true,
          role: input.role ?? defaultRole(input.level),
          testId: input.testId,
          attrs: input.attrs,
          stack: input.stack,
          append: input.append,
          group: input.group,
          onClose: input.onClose,
        };
        this.items.set(existing.id, updated);
        if (durationChanged || (durationMs > 0 && textChanged)) this.schedule(existing.id, durationMs);
      } else {
        const id = `n${this.nextId++}`;
        const notification: AppNotification = {
          id,
          sequence: ++this.nextSequence,
          source: sourceId,
          sourceKey,
          type: input.type,
          level: input.level,
          text: input.text,
          durationMs,
          link: input.link,
          closable: input.closable ?? true,
          role: input.role ?? defaultRole(input.level),
          testId: input.testId,
          attrs: input.attrs,
          stack: input.stack,
          append: input.append,
          group: input.group,
          onClose: input.onClose,
        };
        this.items.set(id, notification);
        this.schedule(id, durationMs);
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
      this.close(id);
    }, durationMs);
    this.timers.set(id, handle);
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
