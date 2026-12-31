/**
 * Auto backup timer and Web Lock owner (ARD 0145 decisions 1, 7, 9). One owner id and lock per
 * page load; one tick per interval; no backup while the last backup is current or a slice runs;
 * a tick waits until the last edit is 3 s old (at most 10 s) so painting strokes are not split.
 */
import { notifications } from "../notifications/center";
import { currentPreferences } from "./preferenceActions";
import { documentArguments } from "./presetSlice";
import {
  backupPoint,
  isProjectChangedForBackup,
  isProjectUpToDate,
  isProjectUpToDateForBackup,
  markBackupSaved,
} from "./projectDirty";
import {
  type BackupOwnerRecord,
  clearBackup,
  readBackupOwners,
  setBackupFailureHandler,
  storeBackup,
} from "./backupStore";
import { useApp } from "./store";

const MESH_WAIT_MS = 3_000;

/** This page load's backup owner id (new every load; never sessionStorage). */
export const backupOwner = crypto.randomUUID();

function holdLock() {
  void navigator.locks.request(`ares-backup/${backupOwner}`, () => new Promise<void>(() => {}));
}

/** Owners whose page was left on purpose; the next start deletes their backups (ARD 0145 decision 2). */
const CLOSED_KEY = "ares.backupClosed";
let leaveAsked = false;

const closedOwners = () => JSON.parse(localStorage.getItem(CLOSED_KEY) ?? "[]") as string[];

/** After "Stay" the next input takes the leave-question acknowledgement back. */
export function leaveQuestionShown() {
  leaveAsked = true;
  const back = () => {
    leaveAsked = false;
  };
  for (const type of ["pointerdown", "keydown"]) window.addEventListener(type, back, { once: true, capture: true });
}

function markClosed(event: PageTransitionEvent) {
  if (restarting || event.persisted || !(leaveAsked || isProjectUpToDate())) return;
  localStorage.setItem(CLOSED_KEY, JSON.stringify([...closedOwners(), backupOwner]));
}

async function deleteClosedBackups(): Promise<void> {
  const closed = closedOwners();
  if (closed.length === 0) return;
  for (const owner of closed) await clearBackup(owner);
  // Another tab may have closed in the meantime.
  localStorage.setItem(CLOSED_KEY, JSON.stringify(closedOwners().filter((owner) => !closed.includes(owner))));
}

let started = false;
let running = false;
let timer: ReturnType<typeof setTimeout> | undefined;
let lastTick = Date.now();
let lastEdit = Date.now();
let waitDue: number | undefined;
let lastState = useApp.getState();
let closedDeletion: Promise<void> | undefined;
let restarting = false;
let lastSuccessfulBackup: number | null = null;

/** Local time of the last successful backup, or null before one (or after a save drops it). */
export const lastBackupAt = () => lastSuccessfulBackup;

/** True while the page reloads for an engine restart (no leave question and no closed marker). */
export const isRestarting = () => restarting;
export function setRestarting() {
  restarting = true;
}

function clearTimer() {
  if (timer !== undefined) clearTimeout(timer);
  timer = undefined;
}

function readInterval() {
  const preferences = currentPreferences();
  return preferences.autoBackup && preferences.backupIntervalSeconds > 0 ? preferences.backupIntervalSeconds * 1000 : 0;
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

export async function performBackup(): Promise<boolean> {
  const requested = backupPoint();
  const state = useApp.getState();
  const { file, plater, scene } = state;
  if (!file || !plater || !scene) return false;
  const args = await documentArguments();
  if (useApp.getState().plater !== plater || useApp.getState().file !== file) return false;
  const patch =
    args.kind === "profiles"
      ? await plater.backupWithProfiles(args.catalog, args.profiles, args.request)
      : await plater.backup(args.overrides);
  if (useApp.getState().plater !== plater || useApp.getState().file !== file) return false;
  const updatedAt = Date.now();
  const saved = await storeBackup({
    owner: backupOwner,
    origin: state.projectFile ?? "",
    manifest: patch.manifest,
    written: patch.written,
    removed: patch.removed,
    updatedAt,
  });
  if (saved) {
    markBackupSaved(requested);
    lastSuccessfulBackup = updatedAt;
  }
  return saved;
}

/** Runs `use` with the newest backup whose page is gone; its lock keeps other pages from offering it too. */
export async function withRestoreCandidate(use: (owner: BackupOwnerRecord) => Promise<void>) {
  await closedDeletion;
  const owners = (await readBackupOwners()).sort((left, right) => right.updatedAt - left.updatedAt);
  for (const owner of owners) {
    const taken = await navigator.locks.request(`ares-backup/${owner.owner}`, { ifAvailable: true }, async (lock) => {
      if (lock) await use(owner);
      return lock !== null;
    });
    if (taken) return;
  }
}

async function tick() {
  timer = undefined;
  if (!started) return;
  const now = Date.now();
  const interval = readInterval();
  if (interval === 0) return;
  if (running) return;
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

/** A saved project has no backup; the next one writes every member again. */
export async function dropBackup() {
  lastSuccessfulBackup = null;
  try {
    await clearBackup(backupOwner);
  } catch (error) {
    console.warn("The backup of the saved project could not be deleted", error);
  }
  await useApp.getState().plater?.forgetBackup();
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
  window.addEventListener("pagehide", markClosed);
  closedDeletion = deleteClosedBackups().catch((error) => console.warn("Could not delete a closed backup", error));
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
