import type { ModelFile } from "./store";

const VERSION = 1;
const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** An imported preset file (MainFrame::load_config_file, MainFrame.cpp:3723-3745). */
export interface StoredImport {
  filename: string;
  bytes: Uint8Array;
}

const DB = "ares";
const IMPORTS = "presetImports";

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, VERSION);
    request.onupgradeneeded = () => request.result.createObjectStore(IMPORTS, { autoIncrement: true });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error!);
  });
}

function done(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error!);
  });
}

const isStoredImport = (value: unknown): value is { version: number } & StoredImport =>
  isRecord(value) &&
  value.version === VERSION &&
  typeof value.filename === "string" &&
  value.bytes instanceof Uint8Array;

/** Imports in import order with their keys; malformed entries are deleted. */
export async function loadImports(): Promise<{ key: IDBValidKey; file: StoredImport }[]> {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  const store = transaction.objectStore(IMPORTS);
  const entries: { key: IDBValidKey; file: StoredImport }[] = [];
  store.openCursor().onsuccess = (event) => {
    const cursor = (event.target as IDBRequest<IDBCursorWithValue | null>).result;
    if (!cursor) return;
    const value: unknown = cursor.value;
    if (isStoredImport(value))
      entries.push({ key: cursor.key, file: { filename: value.filename, bytes: value.bytes } });
    else cursor.delete();
    cursor.continue();
  };
  await done(transaction);
  db.close();
  return entries;
}

export async function saveImports(files: StoredImport[]): Promise<IDBValidKey[]> {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  const store = transaction.objectStore(IMPORTS);
  const requests = files.map(({ filename, bytes }) => store.add({ version: VERSION, filename, bytes }));
  await done(transaction);
  db.close();
  return requests.map((request) => request.result);
}

export async function replaceImports(files: StoredImport[]): Promise<IDBValidKey[]> {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  const store = transaction.objectStore(IMPORTS);
  store.clear();
  const requests = files.map(({ filename, bytes }) => store.add({ version: VERSION, filename, bytes }));
  await done(transaction);
  db.close();
  return requests.map((request) => request.result);
}

/** Deletes an import whose file no longer parses. */
export async function deleteImport(key: IDBValidKey) {
  const db = await openDb();
  const transaction = db.transaction(IMPORTS, "readwrite");
  transaction.objectStore(IMPORTS).delete(key);
  await done(transaction);
  db.close();
}

/** The file and printer an engine restart reopens (engineRecovery.ts). */
export interface RecoveryRecord {
  file: ModelFile;
  printer: string | null;
}

const RECOVERY_DB = "ares-recovery";
const RECOVERY = "recovery";

function openRecoveryDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(RECOVERY_DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(RECOVERY);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error!);
  });
}

export async function saveRecovery(record: RecoveryRecord) {
  const db = await openRecoveryDb();
  const transaction = db.transaction(RECOVERY, "readwrite");
  transaction.objectStore(RECOVERY).put(record, 0);
  await done(transaction);
  db.close();
}

/** The recovery record, deleted in the same transaction that reads it: user files are never kept. */
export async function takeRecovery(): Promise<RecoveryRecord | undefined> {
  const db = await openRecoveryDb();
  const transaction = db.transaction(RECOVERY, "readwrite");
  const store = transaction.objectStore(RECOVERY);
  const read = store.get(0);
  store.delete(0);
  await done(transaction);
  db.close();
  return read.result as RecoveryRecord | undefined;
}
