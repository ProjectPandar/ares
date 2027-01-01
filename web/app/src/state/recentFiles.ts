/**
 * Browser recent files: metadata in `entries` and project bytes in `files` (one IndexedDB
 * database), newest first, at most 18 (`MainFrame.cpp:412,458,4485-4499`); the oldest copy
 * goes when the store is full. Opening and clearing touch only the records involved.
 */
import { currentPreferences } from "./preferenceActions";
import { projectHandleOf } from "./projectHandle";
import { useApp } from "./store";

export interface RecentProject {
  id: number;
  filename: string;
  savedAt: number;
  handle?: FileSystemFileHandle;
}

const DB = "ares-recent";
const ENTRIES = "entries";
const FILES = "files";
export function maxRecentCount(): number {
  const value = currentPreferences().maxRecentCount;
  return Math.min(999, Math.max(0, Number.isInteger(value) ? value : 18));
}

let lastSavedAt = 0;
const nextSavedAt = () => {
  lastSavedAt = Math.max(Date.now(), lastSavedAt + 1);
  return lastSavedAt;
};

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      db.createObjectStore(ENTRIES, { keyPath: "id", autoIncrement: true });
      db.createObjectStore(FILES);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error!);
  });
}

function done(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error!);
    transaction.onabort = () => reject(transaction.error!);
  });
}

const newestFirst = (entries: RecentProject[]) =>
  entries.sort((left, right) => right.savedAt - left.savedAt || right.id - left.id);

/** Keeps the newest `max` entries (and their files); 0 clears the history. */
export async function pruneRecentProjects(max = maxRecentCount()): Promise<RecentProject[]> {
  const limit = Math.min(999, Math.max(0, max));
  const db = await openDb();
  let kept: RecentProject[] = [];
  try {
    const transaction = db.transaction([ENTRIES, FILES], "readwrite");
    const entries = transaction.objectStore(ENTRIES);
    const files = transaction.objectStore(FILES);
    const request = entries.getAll();
    request.onsuccess = () => {
      const all = newestFirst(request.result as RecentProject[]);
      kept = all.slice(0, limit);
      for (const entry of all.slice(limit)) {
        entries.delete(entry.id);
        files.delete(entry.id);
      }
    };
    await done(transaction);
  } finally {
    db.close();
  }
  useApp.setState({ recentFiles: kept });
  return kept;
}

/** Metadata only: the project bytes are never read to list the menu. */
export async function loadRecentProjects(): Promise<RecentProject[]> {
  const db = await openDb();
  try {
    const transaction = db.transaction(ENTRIES, "readonly");
    const request = transaction.objectStore(ENTRIES).getAll();
    await done(transaction);
    return newestFirst(request.result as RecentProject[]);
  } finally {
    db.close();
  }
}

export async function refreshRecentFiles() {
  await pruneRecentProjects();
}

export function recentError(error: unknown) {
  useApp.setState({ recentError: error instanceof Error ? error.message : String(error) });
}

function putProject(
  db: IDBDatabase,
  filename: string,
  bytes: Uint8Array,
  handle: FileSystemFileHandle | null,
): Promise<void> {
  return new Promise((resolve, reject) => {
    const transaction = db.transaction([ENTRIES, FILES], "readwrite");
    const entries = transaction.objectStore(ENTRIES);
    const files = transaction.objectStore(FILES);
    const listRequest = entries.getAll();
    listRequest.onsuccess = () => {
      const existing = newestFirst(listRequest.result as RecentProject[]);
      for (const entry of existing.filter((candidate) => candidate.filename === filename)) {
        entries.delete(entry.id);
        files.delete(entry.id);
      }
      const limit = maxRecentCount();
      if (limit <= 0) return;
      const remaining = existing.filter((entry) => entry.filename !== filename);
      for (const entry of remaining.slice(limit - 1)) {
        entries.delete(entry.id);
        files.delete(entry.id);
      }
      const added = entries.add({ filename, savedAt: nextSavedAt(), ...(handle ? { handle } : {}) });
      added.onsuccess = () => files.put(bytes, Number(added.result));
    };
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error!);
    transaction.onabort = () => reject(transaction.error!);
  });
}

/** Stores a copy, newest first; on a full store only the oldest entry and file go first. */
export async function addRecentProject(
  filename: string,
  bytes: Uint8Array,
  handle: FileSystemFileHandle | null = null,
) {
  const db = await openDb();
  try {
    for (;;) {
      try {
        await putProject(db, filename, bytes, handle);
        break;
      } catch (error) {
        const oldest = (await loadRecentProjects()).at(-1);
        if (!oldest) throw error;
        await removeRecentProject(oldest.id);
      }
    }
  } finally {
    db.close();
  }
  await refreshRecentFiles();
}

/** Adds model files in selection order, awaiting each copy so the last file is newest. */
export async function addRecentModelFiles(files: readonly File[]) {
  for (const file of files) {
    const bytes = new Uint8Array(await file.arrayBuffer());
    await addRecentProject(file.name, bytes, projectHandleOf(file));
  }
}

/** Reads one project copy; undefined when its file record is missing. */
export async function readRecentProject(id: number): Promise<Uint8Array | undefined> {
  const db = await openDb();
  try {
    const transaction = db.transaction(FILES, "readonly");
    const request = transaction.objectStore(FILES).get(id);
    await done(transaction);
    return request.result as Uint8Array | undefined;
  } finally {
    db.close();
  }
}

/** Deletes one entry and its file only. */
export async function removeRecentProject(id: number) {
  const db = await openDb();
  try {
    const transaction = db.transaction([ENTRIES, FILES], "readwrite");
    transaction.objectStore(ENTRIES).delete(id);
    transaction.objectStore(FILES).delete(id);
    await done(transaction);
  } finally {
    db.close();
  }
  await refreshRecentFiles();
}

export async function clearRecentProjects() {
  const db = await openDb();
  try {
    const transaction = db.transaction([ENTRIES, FILES], "readwrite");
    transaction.objectStore(ENTRIES).clear();
    transaction.objectStore(FILES).clear();
    await done(transaction);
  } finally {
    db.close();
  }
  await refreshRecentFiles();
}
