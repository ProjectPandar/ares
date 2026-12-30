/**
 * Content-addressed bed texture/model files (`bed_custom_texture`, `bed_custom_model`).
 * The browser has no absolute paths, so an option value is `<sha256[0..16]>/<File.name>`,
 * keeping files with the same name in different folders apart as the original paths do.
 * The bytes live in their own IndexedDB database; W44 reuses these two functions for
 * Create Printer and preset bundles.
 */
const DB = "ares-bed-files";
const FILES = "files";

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(FILES);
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

/** Stores the file's bytes under the value returned; never deletes earlier files. */
export async function saveBedFile(file: File): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const hash = Array.from(digest.slice(0, 8), (byte) => byte.toString(16).padStart(2, "0")).join("");
  const value = `${hash}/${file.name}`;
  const db = await openDb();
  const transaction = db.transaction(FILES, "readwrite");
  transaction.objectStore(FILES).put(bytes, value);
  await done(transaction);
  db.close();
  return value;
}

/** The stored bytes of an option value, or undefined when this browser has never seen it. */
export async function loadBedFile(value: string): Promise<Uint8Array | undefined> {
  if (!value) return undefined;
  const db = await openDb();
  const transaction = db.transaction(FILES, "readonly");
  const request = transaction.objectStore(FILES).get(value);
  await done(transaction);
  db.close();
  return request.result instanceof Uint8Array ? request.result : undefined;
}
