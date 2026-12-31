/**
 * Auto backup timer and Web Lock owner (ARD 0145 decisions 1, 7, 9). One owner id and lock per
 * page load; one tick per interval; no backup while the last backup is current or a slice runs;
 * a tick waits until the last edit is 3 s old (at most 10 s) so painting strokes are not split.
 */
import { notifications } from "../notifications/center";
import { documentArguments } from "./presetSlice";
import { backupPoint, isProjectChangedForBackup, isProjectUpToDateForBackup, markBackupSaved } from "./projectDirty";
import { setBackupFailureHandler, storeBackup } from "./backupStore";
import { useApp } from "./store";

const DEFAULT_INTERVAL = 10;
const MESH_WAIT_MS = 3_000;

function storedPreference(): { enabled: boolean; interval: number } {
  try {
    const raw = JSON.parse(localStorage.getItem("ares.config") ?? "null") as {
      preferences?: { backup_switch?: unknown; backup_interval?: unknown };
    } | null;
    const enabled = raw?.preferences?.backup_switch !== false;
    const value = raw?.preferences?.backup_interval;
    const interval = Number.isInteger(value) && (value as number) >= 0 ? (value as number) : DEFAULT_INTERVAL;
    return { enabled, interval };
  } catch {
    return { enabled: true, interval: DEFAULT_INTERVAL };
  }
}

function newOwner(): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) return crypto.randomUUID();
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
}

/** This page load's backup owner id (new every load; never sessionStorage). */
export const backupOwner = newOwner();

function holdLock() {
  if (typeof navigator === "undefined" || !("locks" in navigator)) return;
  void navigator.locks.request(`ares-backup/${backupOwner}`, () => new Promise<void>(() => {})).catch(() => undefined);
}

let started = false;
let running = false;
let timer: ReturnType<typeof setTimeout> | undefined;
let lastTick = Date.now();
let lastEdit = Date.now();
let waitDue: number | undefined;
let lastState = useApp.getState();

function clearTimer() {
  if (timer !== undefined) clearTimeout(timer);
  timer = undefined;
}

function readInterval() {
  const { enabled, interval } = storedPreference();
  return enabled && interval > 0 ? interval * 1000 : 0;
}

function scheduleAt(due: number) {
  clearTimer();
  const interval = readInterval();
  if (!started || interval === 0) return;
  timer = setTimeout(() => void tick(), Math.max(0, due - Date.now()));
}

/** Preference change: next backup = last tick + new interval; a passed time runs at once. */
export function intervalChanged() {
  if (!started) return;
  const interval = readInterval();
  if (interval === 0) {
    clearTimer();
    return;
  }
  const due = lastTick + interval;
  if (due <= Date.now()) {
    clearTimer();
    timer = setTimeout(() => void tick(), 0);
  } else scheduleAt(due);
}

async function performBackup(): Promise<void> {
  const requested = backupPoint();
  const state = useApp.getState();
  const { file, plater, scene } = state;
  if (!file || !plater || !scene) return;
  const args = await documentArguments();
  if (useApp.getState().plater !== plater || useApp.getState().file !== file) return;
  const patch =
    args.kind === "profiles"
      ? await plater.backupWithProfiles(args.catalog, args.profiles, args.request)
      : await plater.backup(args.overrides);
  if (useApp.getState().plater !== plater || useApp.getState().file !== file) return;
  const saved = await storeBackup({
    owner: backupOwner,
    origin: state.projectName ?? file.name,
    manifest: patch.manifest,
    written: patch.written,
    removed: patch.removed,
    updatedAt: Date.now(),
  });
  if (saved) markBackupSaved(requested);
}

async function tick() {
  timer = undefined;
  if (!started) return;
  const now = Date.now();
  const interval = readInterval();
  if (interval === 0) return;
  if (running) {
    scheduleAt(lastTick + interval);
    return;
  }
  const state = useApp.getState();
  if (state.slice.status === "slicing") {
    waitDue = undefined;
    lastTick = now;
    scheduleAt(lastTick + interval);
    return;
  }
  if (isProjectUpToDateForBackup(state)) {
    waitDue = undefined;
    lastTick = now;
    scheduleAt(lastTick + interval);
    return;
  }
  waitDue ??= now;
  const age = now - lastEdit;
  if (age < MESH_WAIT_MS && now < waitDue + 10_000) {
    scheduleAt(Math.min(lastEdit + MESH_WAIT_MS, waitDue + 10_000));
    return;
  }
  waitDue = undefined;
  lastTick = now;
  running = true;
  try {
    await performBackup();
  } catch {
    notifications.publish({
      type: "backup-warning",
      level: "warning",
      text: "Auto backup failed. The project will be backed up again later.",
      closable: true,
      testId: "backup-warning",
      role: "alert",
    });
  } finally {
    running = false;
    lastTick = Date.now();
    scheduleAt(lastTick + interval);
  }
}

/** Starts the timer for this page (part 5 preferences start it in the app). */
export function startAutoBackup() {
  if (started) return;
  started = true;
  holdLock();
  setBackupFailureHandler(async () => {
    await useApp.getState().plater?.forgetBackup();
  });
  lastTick = Date.now();
  lastEdit = Date.now();
  lastState = useApp.getState();
  scheduleAt(lastTick + readInterval());
}

export function stopAutoBackup() {
  started = false;
  clearTimer();
}

useApp.subscribe((state) => {
  if (
    state.scene !== lastState.scene ||
    state.undoModified !== lastState.undoModified ||
    state.overrides !== lastState.overrides ||
    state.processDraft !== lastState.processDraft ||
    state.filamentDrafts !== lastState.filamentDrafts ||
    state.printerDraft !== lastState.printerDraft ||
    state.presetSelection !== lastState.presetSelection
  ) {
    lastState = state;
    if (isProjectChangedForBackup(state)) lastEdit = Date.now();
  } else lastState = state;
});

/** Installs the start/interval events (tests start the timer with them until part 5). */
export function installAutoBackupEvents() {
  if (typeof window === "undefined") return;
  window.addEventListener("ares-start-auto-backup", () => startAutoBackup());
  window.addEventListener("ares-auto-backup-interval", () => intervalChanged());
}
