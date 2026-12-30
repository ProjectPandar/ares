/**
 * Browser recent files: copies of saved/opened projects in IndexedDB, newest first, at most
 * 18 (`MainFrame.cpp:412,458,4485-4499`); the oldest copies go first when the store is full.
 * The last submenu entry deletes all of them (browser difference; no path list exists).
 */
import { useApp } from "./store";

export interface RecentProject {
  id: number;
  filename: string;
  savedAt: number;
}

interface RecentRecord extends RecentProject {
  bytes: Uint8Array;
}

const DB = "ares-recent";
const STORE = "recent";
const MAX_RECENT = 18;

let lastSavedAt = 0;
const nextSavedAt = () => {
  lastSavedAt = Math.max(Date.now(), lastSavedAt + 1);
  return lastSavedAt;
};

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains(STORE))
        request.result.createObjectStore(STORE, { keyPath: "id", autoIncrement: true });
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

const isRecord = (value: unknown): value is RecentRecord =>
  typeof value === "object" &&
  value !== null &&
  typeof (value as RecentRecord).id === "number" &&
  typeof (value as RecentRecord).filename === "string" &&
  typeof (value as RecentRecord).savedAt === "number" &&
  (value as RecentRecord).bytes instanceof Uint8Array;

function sorted(records: RecentRecord[]) {
  return records.sort((left, right) => right.savedAt - left.savedAt || right.id - left.id);
}

async function allRecords(): Promise<RecentRecord[]> {
  const db = await openDb();
  try {
    const transaction = db.transaction(STORE, "readonly");
    const request = transaction.objectStore(STORE).getAll();
    await done(transaction);
    return sorted((request.result as unknown[]).filter(isRecord));
  } finally {
    db.close();
  }
}

export async function loadRecentProjects(): Promise<RecentProject[]> {
  return (await allRecords()).map(({ id, filename, savedAt }) => ({ id, filename, savedAt }));
}

async function writeRecords(records: RecentRecord[]) {
  const db = await openDb();
  try {
    const transaction = db.transaction(STORE, "readwrite");
    const store = transaction.objectStore(STORE);
    store.clear();
    for (const record of records) store.put(record);
    await done(transaction);
  } finally {
    db.close();
  }
}

async function deleteRecord(id: number) {
  const db = await openDb();
  try {
    const transaction = db.transaction(STORE, "readwrite");
    transaction.objectStore(STORE).delete(id);
    await done(transaction);
  } finally {
    db.close();
  }
}

export async function refreshRecentFiles() {
  const recentFiles = await loadRecentProjects();
  useApp.setState({ recentFiles });
}

/** Stores a copy of the project, newest first; on a full store the oldest copy goes first. */
export async function addRecentProject(filename: string, bytes: Uint8Array) {
  const existing = await allRecords();
  let keep = existing.filter((record) => record.filename !== filename).slice(0, MAX_RECENT - 1);
  const record: Omit<RecentRecord, "id"> & { id?: number } = {
    filename,
    savedAt: nextSavedAt(),
    bytes: bytes.slice(),
  };
  for (;;) {
    try {
      await writeRecords([...keep, record as RecentRecord]);
      await refreshRecentFiles();
      return;
    } catch (error) {
      const oldest = keep.at(-1);
      if (!oldest) throw error;
      await deleteRecord(oldest.id);
      keep = keep.slice(0, -1);
    }
  }
}

export async function removeRecentProject(id: number) {
  await deleteRecord(id);
  await refreshRecentFiles();
}

export async function clearRecentProjects() {
  const db = await openDb();
  try {
    const transaction = db.transaction(STORE, "readwrite");
    transaction.objectStore(STORE).clear();
    await done(transaction);
  } finally {
    db.close();
  }
  await refreshRecentFiles();
}

/** `open_recent_project` (`MainFrame.cpp:4590-4618`): missing copy reports the Error and leaves the list. */
export async function openRecentProject(entry: RecentProject) {
  const record = (await allRecords()).find((candidate) => candidate.id === entry.id);
  if (!record) {
    await removeRecentProject(entry.id);
    useApp.setState({ recentError: "The project is no longer available." });
    return;
  }
  const [{ withUnsavedProjectConfirm }, { importFile }] = await Promise.all([
    import("./projectClose"),
    import("./actions"),
  ]);
  await withUnsavedProjectConfirm(() =>
    importFile(new File([new Uint8Array(record.bytes)], record.filename, { type: "model/3mf" }), 30),
  );
}
